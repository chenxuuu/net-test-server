# WebSocket 协议

- 端点：`ws://<host>:10240/ws/netlab`
- 只处理文本帧，二进制帧会被忽略。
- 消息为 JSON；没有 `action` 字段的消息视为心跳并忽略。
- 下行 TCP 数据统一使用十六进制字符串，`hex` 固定为 `true`。

## 上行（浏览器 -> 服务端）

### 创建端口 newp

```json
{"action":"newp","type":"tcp"}
```

- `type` 可省略，缺省按 `tcp` 处理；其他类型返回错误。
- 每个会话只能创建一个端口，重复请求返回 `port <port> already created`。

### 发送数据 sendc

```json
{"action":"sendc","client":"Ab3dE9","data":"48656c6c6f","hex":true}
```

- `hex: true`：`data` 按十六进制解码，允许空白分隔；奇数长度或非法字符返回 `hex decode error`。
- `hex: false`：`data` 按 UTF-8 原始文本发送。

### 关闭客户端 closec

```json
{"action":"closec","client":"Ab3dE9"}
```

服务端只会向客户端发送关闭信号，`closed` 事件由客户端任务统一推送。

### 心跳

```json
{}
```

前端每 30 秒发送一次，服务端直接忽略。

## 下行（服务端 -> 浏览器）

| action | 字段 | 说明 |
| --- | --- | --- |
| `port` | `port` | TCP 端口创建成功 |
| `connected` | `client`, `addr` | 设备已连接，`client` 为 6 位随机 id |
| `closed` | `client` | 设备已断开，每个客户端只发送一次 |
| `data` | `client`, `data`, `hex` | 收到设备数据，`data` 为 hex 字符串 |
| `error` | `msg` | 错误信息 |

示例：

```json
{"action":"port","port":59513}
{"action":"connected","client":"Ab3dE9","addr":"[2001:db8::1]:50000"}
{"action":"data","client":"Ab3dE9","data":"48656c6c6f","hex":true}
{"action":"closed","client":"Ab3dE9"}
{"action":"error","msg":"hex decode error"}
```

## 兼容性

协议基本参照 LuatOS netlab 的 WebSocket API。修改消息字段时需要同步：

- 后端 `src/protocol.rs`
- 前端 `web_src/src/types.ts`
- 前端消息处理 `web_src/src/composables/useWebSocket.ts`
