# 开发与运行

## 环境要求

- Rust：edition 2021，使用 stable 工具链即可（代码用到了 `slice::as_chunks`，需要 Rust 1.88+）
- Node.js：Vite 7 要求 Node 20.19+ 或 22.12+，仓库开发时使用 Node 24
- 前端依赖位于 `web_src/`，后端依赖通过 Cargo 管理

## 后端

```bash
cargo run                    # 默认以 web/ 作为静态目录，监听 10240
cargo run -- ../some/dir     # 指定静态资源目录（会自动补齐末尾 /）
RUST_LOG=info cargo run      # 输出运行日志；不设置时几乎没有日志
cargo test                   # 单元测试：hex 编解码、端口分配
cargo build --release        # release profile 开启 LTO
cargo clippy --all-targets -- -D warnings
```

## 前端

```bash
cd web_src
npm install
npm run dev      # 开发服务器，/ws 代理到 ws://localhost:10240
npm run build    # vue-tsc -b && vite build，输出到 ../web
```

前端没有测试和 lint 脚本；`vue-tsc` 在 build 时做类型检查（开启了 `noUnusedLocals`）。

## 配置

### 服务端（src/config.rs）

| 配置项 | 默认值 | 说明 |
| --- | --- | --- |
| `BIND_ADDRESS` | `"::"` | HTTP 与临时 TCP 端口的默认监听地址 |
| `DEFAULT_HTTP_PORT` | `10240` | HTTP / WebSocket 默认端口 |
| `DEFAULT_STATIC_DIR` | `"web"` | 未传命令行参数时的静态目录 |
| `TCP_PORT_RANGE` | `50000..=60000` | 分配给浏览器会话的临时 TCP 端口范围 |
| `TCP_READ_BUFFER` | `4096` | 单个 TCP 连接的读缓冲大小 |
| `UDP_READ_BUFFER` | `65535` | 单个 UDP 数据报的读缓冲大小 |
| `MAX_UDP_PEERS` | `64` | 单个会话最多跟踪的 UDP 对端数量 |
| `TLS_HANDSHAKE_TIMEOUT_SECS` | `10` | TLS 握手超时时间（秒） |
| `EVENT_CHANNEL_CAPACITY` | `256` | 发往浏览器的有界事件队列容量 |
| `CLIENT_CHANNEL_CAPACITY` | `64` | 单个 TCP 客户端下行数据队列容量 |

### 环境变量覆盖

| 变量 | 说明 |
| --- | --- |
| `HTTP_BIND` | HTTP / WebSocket 监听地址，默认取 `BIND_ADDRESS`；生产部署通常设为 `127.0.0.1` |
| `HTTP_PORT` | HTTP / WebSocket 端口，默认 `DEFAULT_HTTP_PORT` |
| `TCP_BIND` | 临时 TCP 端口的监听地址，默认取 `BIND_ADDRESS`；设备直连这些端口，必须公网可达 |
| `UDP_BIND` | 临时 UDP 端口的监听地址，默认取 `TCP_BIND` / `BIND_ADDRESS` |
| `WSS_CERT` | WSS 证书链路径，默认 `/home/ubuntu/wss_cert/fullchain.pem` |
| `WSS_KEY` | WSS 私钥路径，默认 `/home/ubuntu/wss_cert/privkey.pem` |

HTTP 相关变量由 `src/main.rs` 读取，`TCP_BIND` 在每次创建临时监听端口时由 `src/tcp.rs` 读取。

`WSS_CERT` / `WSS_KEY` 在每次 WSS 握手前检查文件修改时间与大小，内容变化后自动重新加载，无需重启；加载失败（例如证书正在被覆盖）时继续使用上一份证书。文件不存在时回退到自签名证书，便于本地调试。

### 前端（web_src/src/config.ts）

| 配置项 | 说明 |
| --- | --- |
| `SERVER_IPV4` / `SERVER_IPV6` | 页面展示给设备连接的服务器公网地址，固定值，不做自动获取 |
| `WS_PATH` | WebSocket 路径，默认 `/ws/netlab`，需与 `src/main.rs` 路由一致 |
| `HEARTBEAT_INTERVAL` | 心跳间隔，默认 30 秒，发送 `{}` |
| `RECONNECT_DELAY` / `MAX_RECONNECT_ATTEMPTS` | 断线重连间隔与最大次数 |

## 构建与部署

- `web_src/vite.config.ts` 设置了 `base: './'`、`outDir: ../web`、`emptyOutDir: true`。
- `web/` 是提交到仓库的构建产物，修改 `web_src/` 后必须重新执行 `npm run build`，否则线上仍是旧版本。
- 生产环境前后端同源，前端用 `window.location.host` 拼接 `WS_PATH`。反向代理需要把 WebSocket 的 `Upgrade` / `Connection` 头透传，否则握手会失败。
- 后端静态目录由第一个命令行参数决定，例如 `./net-test-server /var/www/net-test/web/`。

### 生产部署示例

当前部署目录为 `/opt/net-test-server`：

```
/opt/net-test-server/
├── net-test-server
└── web/
```

systemd 单元 `/etc/systemd/system/net-test-server.service` 的关键配置：

```ini
[Service]
User=net-test
WorkingDirectory=/opt/net-test-server
Environment=HTTP_BIND=127.0.0.1
Environment=HTTP_PORT=23380
Environment=WSS_CERT=/opt/net-test-server/certs/fullchain.pem
Environment=WSS_KEY=/opt/net-test-server/certs/privkey.pem
ExecStart=/opt/net-test-server/net-test-server /opt/net-test-server/web/
Restart=always
```

- `systemctl enable --now net-test-server` 实现开机自启。
- HTTP/WebSocket 只监听 `127.0.0.1:23380`，由 nginx 反向代理对外提供服务。
- 设备使用的临时端口（50000–60000）的 TCP 与 UDP 都必须由防火墙放行；1Panel 等面板默认会丢弃未放行端口。WSS 走 TCP，不需要额外放行其它端口。

### WSS 证书更新

生产环境把证书放在 `/home/ubuntu/wss_cert/fullchain.pem` 与 `privkey.pem`，部署时通过 `net-test-certs.path` 监听该目录：

- 证书变化后触发 `net-test-certs.service`，同步到 `/opt/net-test-server/certs`（`root:net-test 640`），服务以 `net-test` 用户读取。
- 服务在下次 WSS 握手时发现文件变化并自动重新加载，无需重启。
- 更新证书后可用 `journalctl -u net-test-certs -n 20` 与 `journalctl -u net-test-server | grep 'wss certificate'` 确认。
- 日志：`journalctl -u net-test-server -f`。

## 调试

- 排查服务端问题时用 `RUST_LOG=info cargo run`，可以看到端口监听、客户端连接/断开等日志。
- 每个会话只允许创建一个 TCP 端口；重复请求 `newp` 会收到 `error` 事件。
- 临时端口耗尽时返回 `no more free ports`，通常是旧会话未正常断开，先检查是否有残留连接。

## 常见问题

### Windows 本地调试连不上 IPv4

默认监听 `::`。Linux 下 IPv6 socket 同时接受 IPv4，但 Windows 默认只收 IPv6。把 `src/config.rs` 中的 `BIND_ADDRESS` 改为 `0.0.0.0`，或分别设置 `HTTP_BIND=0.0.0.0` / `TCP_BIND=0.0.0.0`，即可只走 IPv4。

### 修改了前端但页面没变化

先执行 `cd web_src && npm run build`，再重启后端或刷新页面；开发时应使用 `npm run dev`，不要直接打开构建后的页面。

### TLS 设备连接失败

服务端使用运行时生成的自签名证书（CN 为 `rcgen self signed cert`）。设备/测试客户端需要关闭证书校验，或手动信任证书后才能完成握手；握手超时默认 10 秒。

### 端口被占用

`run_listener` 绑定失败会推送 `open port <port> failed` 错误，并释放该端口。检查系统是否有其他进程占用了 50000–60000 之间的端口。
