# 部署教程

以 Debian / Ubuntu + systemd + nginx 为例，把 net-test-server 部署到一台有公网 IP 的服务器。

## 架构

```text
浏览器 --HTTP/WebSocket--> nginx --127.0.0.1:23380--> net-test-server
                                                            |
设备 <--------- TCP / UDP（50000-60000，公网直连）----------+
```

- HTTP 与 WebSocket 只监听回环地址，由 nginx 对外提供服务。
- 设备直接连接 50000-60000 的临时端口，这些端口必须公网可达。

## 前置条件

- Linux 服务器（x86_64 / aarch64），有公网 IPv4 或 IPv6
- 编译需要 Rust 1.88+ 与 Node.js 20.19+ / 22.12+
- 防火墙放行：nginx 端口（80 / 443）、临时端口 50000-60000 的 **TCP 与 UDP**

## 1. 构建

推荐在本地或 CI 构建后上传，低配服务器直接编译容易内存不足。

```bash
cd web_src && npm install && npm run build && cd ..
cargo build --release
```

产物：`target/release/net-test-server` 与 `web/`。

打包：

```bash
mkdir -p bundle/web
cp target/release/net-test-server bundle/
cp -r web/. bundle/web/
tar -czf bundle.tar.gz -C bundle net-test-server web
```

## 2. 安装

```bash
sudo useradd --system --no-create-home --shell /usr/sbin/nologin net-test
sudo mkdir -p /opt/net-test-server
sudo tar -xzf bundle.tar.gz -C /opt/net-test-server
sudo chown -R root:root /opt/net-test-server
sudo chmod 755 /opt/net-test-server/net-test-server
sudo find /opt/net-test-server/web -type d -exec chmod 755 {} +
sudo find /opt/net-test-server/web -type f -exec chmod 644 {} +
```

目录结构：

```text
/opt/net-test-server/
├── net-test-server
├── web/
└── certs/            # 可选，WSS 证书副本
```

## 3. systemd

`/etc/systemd/system/net-test-server.service`：

```ini
[Unit]
Description=net-test-server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=net-test
Group=net-test
WorkingDirectory=/opt/net-test-server
Environment=RUST_LOG=info
Environment=HTTP_BIND=127.0.0.1
Environment=HTTP_PORT=23380
Environment=WSS_CERT=/opt/net-test-server/certs/fullchain.pem
Environment=WSS_KEY=/opt/net-test-server/certs/privkey.pem
ExecStart=/opt/net-test-server/net-test-server /opt/net-test-server/web/
Restart=always
RestartSec=3
NoNewPrivileges=true
PrivateTmp=true

[Install]
WantedBy=multi-user.target
```

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now net-test-server
systemctl status net-test-server --no-pager
```

常用环境变量：

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `HTTP_BIND` | `::` | HTTP / WebSocket 监听地址，反向代理场景设为 `127.0.0.1` |
| `HTTP_PORT` | `10240` | HTTP / WebSocket 端口 |
| `TCP_BIND` | `::` | 临时 TCP 端口监听地址，必须公网可达 |
| `UDP_BIND` | 同 `TCP_BIND` | 临时 UDP 端口监听地址 |
| `WSS_CERT` / `WSS_KEY` | `/home/ubuntu/wss_cert/*.pem` | WSS 证书与私钥 |

## 4. nginx

```nginx
server {
    listen 80;
    server_name example.com;

    location / {
        proxy_pass http://127.0.0.1:23380;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_read_timeout 3600s;
    }
}
```

- `Upgrade` / `Connection` 必须透传，否则 `/ws/netlab` 握手会 400。
- 前端用 `window.location.host` 拼接 WebSocket 地址，请保持 nginx 的访问域名 / 端口与浏览器一致。
- 页面空闲时靠 30 秒心跳保活，`proxy_read_timeout` 不要设得太小。

## 5. WSS 证书

准备 `fullchain.pem`（含中间证书）与 `privkey.pem`，放到服务用户可读的位置：

```bash
sudo mkdir -p /opt/net-test-server/certs
sudo install -m 0640 -o root -g net-test fullchain.pem /opt/net-test-server/certs/fullchain.pem
sudo install -m 0640 -o root -g net-test privkey.pem /opt/net-test-server/certs/privkey.pem
```

- 服务在每次 WSS 握手前检查证书文件的修改时间与大小，变化后自动重载，**无需重启**。
- 新证书读取失败（例如正在被覆盖）时会继续使用上一份，更新过程不影响现有连接。
- 证书域名必须与设备连接的域名一致，设备不需要关闭证书校验。

如果证书由 certbot 等工具写到其它目录，可以用 systemd path unit 监听并复制：

```ini
# /etc/systemd/system/net-test-certs.path
[Path]
PathChanged=/etc/letsencrypt/live/example.com
Unit=net-test-certs.service
```

对应的 `net-test-certs.service` 执行 `install -m 0640 -o root -g net-test ...` 复制证书即可；也可以用 cron 定时同步。

## 6. 防火墙

```bash
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw allow 50000:60000/tcp
sudo ufw allow 50000:60000/udp
```

1Panel、宝塔等面板默认丢弃未放行端口，需要在面板里单独放行 50000-60000 的 TCP 与 UDP，否则设备连不上临时端口。

## 7. 验证

```bash
curl -I http://127.0.0.1:23380/     # 200 OK
ss -ltnp | grep 23380               # 127.0.0.1:23380
```

浏览器打开站点 → 创建 TCP 端口 → 用 `nc` 或设备连接页面显示的公网地址，页面应出现设备并可以收发数据。

## 8. 升级

```bash
sudo systemctl stop net-test-server
sudo tar -xzf bundle.tar.gz -C /opt/net-test-server
sudo chmod 755 /opt/net-test-server/net-test-server
sudo systemctl start net-test-server
```

前端文件名带内容 hash，升级后刷新页面即可；如果看到旧界面，强制刷新一次缓存。

## 9. 排查

| 现象 | 排查方向 |
| --- | --- |
| 页面能打开，设备连不上 | 临时端口 50000-60000 的 TCP / UDP 是否放行；`ss -ltnp` 看端口是否在监听 |
| WebSocket 握手失败 | nginx 是否透传 `Upgrade` / `Connection` |
| WSS 握手失败 | `journalctl -u net-test-server | grep 'wss certificate'` 确认证书已加载；域名是否匹配 |
| 提示 no more free ports | 旧会话未正常释放，检查是否有残留连接 |
| 502 Bad Gateway | 后端未运行：`systemctl status net-test-server` |

日志：`journalctl -u net-test-server -f`
