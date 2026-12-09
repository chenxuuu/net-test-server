# WebSocket 协议

- 端点：`ws://<host>:10240/ws/netlab`
- 只处理文本帧，二进制帧会被忽略。
- 消息为 JSON；没有 `action` 字段的消息视为心跳并忽略。
- 下行 TCP / TLS / WS / WSS / UDP 数据统一使用十六进制字符串，`hex` 固定为 `true`。

## 上行（浏览器 -> 服务端）

### 创建端口 newp

```json
{"action":"newp","type":"tcp"}
{"action":"newp","type":"udp"}
{"action":"newp","type":"tls"}
{"action":"newp","type":"ws"}
{"action":"newp","type":"wss"}
```

- `type` 支持 `tcp`、`udp`、`tls`、`ws` 和 `wss`，可省略，缺省按 `tcp` 处理；其他类型返回错误。
- 每个会话只能创建一个端口，重复请求返回 `port <port> already created`。

### 发送数据 sendc

```json
{"action":"sendc","client":"Ab3dE9","data":"48656c6c6f","hex":true}
```

- `hex: true`：`data` 按十六进制解码，允许空白分隔；奇数长度或非法字符返回 `hex decode error`。
- `hex: false`：`data` 按 UTF-8 原始文本发送。
- TCP / TLS 会写入连接；WS / WSS 会发送一帧（可打印 UTF-8 用文本帧，否则用二进制帧，payload 字节不变）；UDP 会把 `data` 作为单个数据报发送给该对端。

### 关闭客户端 closec

```json
{"action":"closec","client":"Ab3dE9"}
```

- TCP / TLS / WS / WSS：只发送关闭信号，`closed` 事件由客户端任务统一推送。
- UDP：立即移除该对端并推送 `closed`；同一地址再次发来数据时会以新 id 重新出现。

### 关闭端口 closep

```json
{"action":"closep"}
```

停止监听、释放端口并断开该端口下的所有设备，服务端随后推送 `port_closed`。关闭后可以在同一会话中重新创建 TCP、UDP、TLS、WS 或 WSS 端口。

### 心跳

```json
{}
```

前端每 30 秒发送一次，服务端直接忽略。

## UDP 行为

- UDP 没有连接概念。某个来源地址的第一条数据报会注册为一个设备，并推送 `connected`。
- 同一来源地址（IP + 端口）之后的数据报复用同一个 `client` id。
- 服务端不会主动判断 UDP 设备离线；对端只在 `closec` 或浏览器会话结束时移除。
- 单个会话最多跟踪 64 个 UDP 对端（`MAX_UDP_PEERS`），超出后新来源的数据报会被丢弃。
- UDP 数据报最大负载为 65507 字节，下行仍编码为 hex 字符串。

## TLS 行为

- 服务端启动时生成一张自签名证书，进程内所有 TLS 端口共用。
- 设备需要关闭证书校验或手动信任该证书，否则握手会失败。
- 握手超时时间为 10 秒；握手成功后行为与 TCP 完全一致，同样使用 `connected` / `data` / `sendc` / `closec` / `closed`。
- 普通 TCP 客户端连接 TLS 端口不会产生 `connected` 事件。

## WS 行为

- 设备以 **WebSocket 客户端** 身份连接临时端口，任意路径都接受，例如 `ws://<服务器IP>:<端口>/`。
- 握手成功后与 TCP 行为一致：同样使用 `connected` / `data` / `sendc` / `closec` / `closed`。
- 设备发来的文本帧和二进制帧都会转成 hex 推给浏览器，两者不做区分。
- 浏览器下发的数据：合法 UTF-8 用文本帧发送，否则用二进制帧；两种方式的 payload 字节与 TCP 一致。
- 设备发送 Ping 时服务端会回 Pong；设备发送 Close 或连接异常时推送一次 `closed`。
- 需要加密时使用 WSS 端口：`wss://wss.luatos.org:<端口>/`。

## WSS 行为

- WSS 是 TLS 上的 WebSocket，设备连接 `wss://wss.luatos.org:<端口>/`（需要能解析该域名）。
- 服务端使用域名证书，握手时会校验证书链，设备端无需关闭证书校验。
- 证书文件由运维放在服务器的证书目录，文件更新后服务会自动重新加载，无需重启。
- 除 TLS 握手外，其余行为与 WS 完全一致：`connected` / `data` / `sendc` / `closec` / `closed`。

## 下行（服务端 -> 浏览器）

| action | 字段 | 说明 |
| --- | --- | --- |
| `port` | `port`, `type` | 端口创建成功，`type` 为 `tcp`、`udp`、`tls`、`ws` 或 `wss` |
| `port_closed` | `port` | 端口已关闭，监听停止且端口释放 |
| `connected` | `client`, `addr` | TCP / TLS / WS / WSS 设备已连接，或 UDP 首次发现某来源，`client` 为 6 位随机 id |
| `closed` | `client` | 设备已断开 / UDP 对端已移除，每个客户端只发送一次 |
| `data` | `client`, `data`, `hex` | 收到设备数据，`data` 为 hex 字符串 |
| `error` | `msg` | 错误信息 |

示例：

```json
{"action":"port","port":59513,"type":"udp"}
{"action":"port_closed","port":59513}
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
