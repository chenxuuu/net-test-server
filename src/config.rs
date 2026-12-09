use std::{net::IpAddr, ops::RangeInclusive, path::PathBuf};

/// 默认监听地址。IPv6 通配地址在 Linux 上同时接受 IPv4 连接。
pub const BIND_ADDRESS: &str = "::";
/// 默认 HTTP / WebSocket 服务端口
pub const DEFAULT_HTTP_PORT: u16 = 10240;
/// 未通过命令行参数指定时，使用的静态资源目录
pub const DEFAULT_STATIC_DIR: &str = "web";
/// 分配给每个浏览器会话的临时 TCP 端口范围（含两端）
pub const TCP_PORT_RANGE: RangeInclusive<u16> = 50000..=60000;
/// 单个 TCP 连接的读缓冲大小
pub const TCP_READ_BUFFER: usize = 4096;
/// 单个 UDP 数据报的读缓冲大小（UDP 最大负载为 65507）
pub const UDP_READ_BUFFER: usize = 65535;
/// 单个会话内最多跟踪的 UDP 对端数量，避免伪造来源耗尽内存
pub const MAX_UDP_PEERS: usize = 64;
/// TLS 握手超时时间（秒），避免空闲连接长期占用任务
pub const TLS_HANDSHAKE_TIMEOUT_SECS: u64 = 10;
/// WSS 证书默认路径（fullchain），可用环境变量 WSS_CERT 覆盖
pub const DEFAULT_WSS_CERT_PATH: &str = "/home/ubuntu/wss_cert/fullchain.pem";
/// WSS 私钥默认路径，可用环境变量 WSS_KEY 覆盖
pub const DEFAULT_WSS_KEY_PATH: &str = "/home/ubuntu/wss_cert/privkey.pem";
/// WebSocket 事件队列容量。队列满时反向阻塞 TCP 读取，形成背压。
pub const EVENT_CHANNEL_CAPACITY: usize = 256;
/// 单个 TCP 客户端下行数据的缓冲队列容量
pub const CLIENT_CHANNEL_CAPACITY: usize = 64;

fn env_ip(name: &str) -> Option<IpAddr> {
    std::env::var(name).ok().map(|value| {
        value
            .parse()
            .unwrap_or_else(|_| panic!("{name} 必须是合法的 IP 地址，当前值: {value}"))
    })
}

fn default_ip() -> IpAddr {
    BIND_ADDRESS
        .parse()
        .expect("BIND_ADDRESS 必须是合法的 IP 地址")
}

/// HTTP / WebSocket 的监听地址，可用 `HTTP_BIND` 环境变量覆盖。
///
/// 部署时通常指向回环（如 `127.0.0.1`），由反向代理对外提供服务。
pub fn http_bind_address() -> IpAddr {
    env_ip("HTTP_BIND").unwrap_or_else(default_ip)
}

/// HTTP / WebSocket 的监听端口，可用 `HTTP_PORT` 环境变量覆盖。
pub fn http_port() -> u16 {
    match std::env::var("HTTP_PORT") {
        Ok(value) => value
            .parse()
            .unwrap_or_else(|_| panic!("HTTP_PORT 必须是合法端口，当前值: {value}")),
        Err(_) => DEFAULT_HTTP_PORT,
    }
}

/// 临时 TCP 端口的监听地址，可用 `TCP_BIND` 环境变量覆盖。
///
/// 设备需要直接连接这些端口，默认监听所有地址。Windows 本地调试仅需 IPv4
/// 时可把 `BIND_ADDRESS` 或 `TCP_BIND` 改为 `0.0.0.0`。
pub fn tcp_bind_address() -> IpAddr {
    env_ip("TCP_BIND").unwrap_or_else(default_ip)
}

/// 临时 UDP 端口的监听地址，可用 `UDP_BIND` 环境变量覆盖，
/// 未设置时回退到 `TCP_BIND` 或 `BIND_ADDRESS`。
pub fn udp_bind_address() -> IpAddr {
    env_ip("UDP_BIND").unwrap_or_else(tcp_bind_address)
}

fn env_path(name: &str, default: &str) -> PathBuf {
    std::env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

/// WSS 证书链路径，可用 WSS_CERT 环境变量覆盖。
///
/// 证书文件变化后会重新加载，无需重启服务。
pub fn wss_cert_path() -> PathBuf {
    env_path("WSS_CERT", DEFAULT_WSS_CERT_PATH)
}

/// WSS 私钥路径，可用 WSS_KEY 环境变量覆盖。
pub fn wss_key_path() -> PathBuf {
    env_path("WSS_KEY", DEFAULT_WSS_KEY_PATH)
}

/// 静态资源目录，取自第一个命令行参数，默认 web/，并补齐末尾分隔符
pub fn static_dir() -> String {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_STATIC_DIR.to_string());
    if dir.ends_with('/') || dir.ends_with('\\') {
        dir
    } else {
        format!("{dir}/")
    }
}
