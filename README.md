# net-test-server

免费在线服务端测试服务。浏览器打开页面即可为当前会话获得一个临时公网端口（TCP / UDP / TLS / WS / WSS），设备连上后即可在浏览器里收发数据，IPv4 / IPv6 均可访问。

## 快速开始

```bash
# 构建前端（输出到 web/）
cd web_src && npm install && npm run build && cd ..

# 启动后端，默认使用 web/ 作为静态目录，监听 10240
RUST_LOG=info cargo run
```

浏览器打开 `http://localhost:10240/`，选择协议并创建端口，即可得到一个公网测试地址。

## 文档

开发与运行相关的文档放在 [docs/](docs/README.md)：

- [开发与运行](docs/development.md)：环境、命令、配置、构建部署、常见问题
- [架构说明](docs/architecture.md)：后端模块、会话生命周期、并发模型与不变量
- [WebSocket 协议](docs/protocol.md)：上行/下行消息格式与示例

## 配置

- 服务端默认监听 `::` 与 10240，可用 `HTTP_BIND` / `HTTP_PORT` / `TCP_BIND` 环境变量覆盖，端口范围等常量见 `src/config.rs`
- 前端展示的固定服务器 IP、WebSocket 路径、心跳与重连参数：`web_src/src/config.ts`

## 部署

当前生产环境部署在 `/opt/net-test-server`，systemd 单元为 `net-test-server.service`，已设置开机自启。

- HTTP/WebSocket 只监听 `127.0.0.1:23380`，由 nginx 反向代理对外提供服务
- 设备使用的临时端口 `50000-60000` 的 TCP 与 UDP 需要在防火墙中放行
- WSS 使用 `wss.luatos.org` 的证书，证书更新后服务会自动重载，无需重启
- 查看日志：`journalctl -u net-test-server -f`
- 部署细节见 [docs/development.md](docs/development.md)

## 说明

项目最初阶段的功能对标 [netlab.luatos.com](https://netlab.luatos.com/)。

## 许可证

GPL-3.0，见 [LICENSE](LICENSE)。
