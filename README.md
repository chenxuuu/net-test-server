# net-test-server

**打开网页，立刻得到一个公网 TCP / UDP / TLS / WS / WSS 服务端。**

在线使用：[netlab.luatos.org](https://netlab.luatos.org/)

设备连不上你的电脑？没有公网 IP、也不会内网穿透？打开这个页面，选一个协议、点一下创建端口，就能拿到一个公网地址。把地址填进设备，连上之后直接在浏览器里收发数据，不需要装任何客户端。

## 能做什么

| 能力 | 说明 |
| --- | --- |
| 五种服务端 | TCP、UDP、TLS（自签名）、WebSocket、WSS（域名证书） |
| 独立会话 | 每个页面一个会话，互不干扰，关闭端口后立即释放 |
| 双栈接入 | IPv4 / IPv6 同时可用，地址点一下即可复制 |
| 多设备 | 同时接入多个设备，可以单独选中某个设备，也可以广播 |
| 收发数据 | HEX / ASCII 切换查看，文本按 UTF-8 发送，内置常用快捷指令 |
| 实时日志 | 连接、断开、收发内容带时间戳，支持清空 |
| 中英双语 | 自动跟随浏览器语言，右上角可手动切换 |

## 三步开始

1. 打开 [netlab.luatos.org](https://netlab.luatos.org/)
2. 选择协议，点击「创建 TCP 端口」（或 UDP / TLS / WS / WSS）
3. 把页面显示的公网地址填进设备，连上后就能收发数据

设备侧只要求支持对应协议，不依赖任何 SDK：

```text
HOST   页面显示的服务器地址（IPv4 或 IPv6）
PORT   页面分配的端口（50000-60000）
```

WebSocket / WSS 直接使用页面给出的完整地址，例如 `ws://<IP>:<端口>/`、`wss://wss.luatos.org:<端口>/`。

## 适用场景

- 调试 4G / NB-IoT / Wi-Fi 模组的 TCP、UDP 连接
- 验证设备上行数据格式、心跳与断线重连
- 让只有公网出口、没有公网 IP 的设备回连到浏览器
- 测试 TLS / WebSocket 客户端的握手与证书校验
- 给自定义二进制协议做快速联调

## 本地运行

```bash
# 构建前端（输出到 web/）
cd web_src && npm install && npm run build && cd ..

# 启动后端，默认以 web/ 作为静态目录，监听 10240
RUST_LOG=info cargo run
```

打开 `http://localhost:10240/` 即可使用。默认监听 `::`，可通过 `HTTP_BIND` / `HTTP_PORT` / `TCP_BIND` / `UDP_BIND` 环境变量覆盖。

## 文档

- [部署教程](docs/deploy.md)：编译、systemd、nginx、证书、防火墙与升级
- [开发与运行](docs/development.md)：环境、命令、配置、调试与常见问题
- [架构说明](docs/architecture.md)：模块划分、会话生命周期、并发模型
- [WebSocket 协议](docs/protocol.md)：控制通道的上行 / 下行消息

## 说明

项目最初阶段的功能对标 [netlab.luatos.com](https://netlab.luatos.com/)，之后陆续扩展了 UDP、TLS、WS、WSS、广播发送与中英双语等功能。

## 许可证

GPL-3.0，见 [LICENSE](LICENSE)。
