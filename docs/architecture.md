# 架构说明

## 总览

```
浏览器 <-- WebSocket(/ws/netlab) --> warp 服务 <-- TCP --> 设备
```

- 每个浏览器 WebSocket 连接对应一个独立的 `Session`。
- 每个 `Session` 最多创建一个临时 TCP 监听端口（默认 50000–60000）。
- 设备连接该端口后成为该会话下的一个 client，浏览器按 client id 收发数据。

## 后端模块（src/）

| 文件 | 职责 |
| --- | --- |
| `main.rs` | 初始化日志，注册 `/ws/netlab` 与静态文件路由，启动 warp |
| `config.rs` | 监听地址、端口、缓冲与队列容量等常量；解析静态目录和监听地址 |
| `protocol.rs` | 下行 `ServerMessage`（serde 内部标签 `action`）与上行命令结构体 |
| `hex.rs` | 十六进制编解码。解码失败返回 `None`，不会 panic |
| `ports.rs` | 全局 `PortAllocator`，`PortLease` 在 Drop 时自动归还端口 |
| `session.rs` | 单会话共享状态：事件队列、shutdown 广播、客户端表、唯一端口号 |
| `ws.rs` | 拆分 WebSocket，启动事件转发任务，分发上行命令 |
| `tcp.rs` | 监听端口、accept 连接、每个 TCP 客户端的读写任务 |

## 会话生命周期

1. `ws::handle` 拆分 WebSocket，创建事件队列和 `Session`，启动转发任务。
2. 浏览器发送 `newp`，`create_port` 先 `claim_port` 再分配 `PortLease`，然后启动 `run_listener`。
3. 监听成功后推送 `port`；每 accept 一个设备连接就启动一个 `run_client`。
4. `run_client` 注册 client、推送 `connected`，随后读方向把数据转 hex 推给浏览器，写方向消费浏览器下发的数据。
5. 设备断开、浏览器执行 `closec`、或会话关闭时，只有 `remove_client` 返回 true 的路径发送一次 `closed`。
6. WebSocket 断开后触发 shutdown，监听、转发与所有客户端任务退出，`PortLease` 随之释放。

## 并发模型

每个会话有三类任务：

- **事件转发任务**：消费 `events` 队列并写入 WebSocket；写失败或会话关闭时退出，并广播 shutdown。
- **监听任务**：持有端口租约，循环 `accept`，用 `select!` 监听 shutdown。
- **客户端任务**：读循环 `select!` 监听 socket 读取、用户关闭、会话关闭；写任务消费下行 channel。

背压与清理：

- `events` 容量 256、客户端下行队列容量 64，队列满时阻塞对应的 TCP 读取，避免无界内存增长。
- `Session::emit` 同时等待队列与 shutdown，浏览器消失后不会留下永久阻塞的任务。
- 会话结束时转发任务会被 abort，防止对端不可达时卡在 WebSocket 写入。

## 关键不变量

1. 每个 WebSocket 会话最多一个监听端口，端口由 `PortLease` 独占，任何退出路径都会释放。
2. `closed` 事件由客户端任务统一发送且只发送一次，其他路径只发关闭信号。
3. 所有 watch 接收端都按“当前值已为 true 就直接退出”处理，禁止在 `changed()` 返回 `Err` 时继续循环。
4. 下行 TCP 数据统一转为十六进制（`hex: true`）。

## 前端结构（web_src/src）

| 文件 | 职责 |
| --- | --- |
| `config.ts` | 全局配置：固定服务器 IP、WS 路径、心跳与重连参数 |
| `composables/useWebSocket.ts` | 连接与状态中心：生命周期、自动重连、心跳、端口/客户端/消息/统计，以及各类上行指令 |
| `types.ts` | 上行/下行消息与客户端状态类型，改协议时需与 `protocol.rs` 同步 |
| `utils.ts` | hex/text 转换（文本按 UTF-8 编码）、格式化、剪贴板 |
| `App.vue` | 界面与交互，状态全部来自 `useWebSocket` |
| `style.css` | 全局样式与主题变量 |

数据流：`App.vue` 调用 `useWebSocket` 的动作 -> WebSocket JSON -> 后端命令处理 -> 事件队列 -> 浏览器状态更新 -> 界面渲染。
