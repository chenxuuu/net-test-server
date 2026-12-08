use std::{collections::HashMap, net::SocketAddr, sync::Arc};

use tokio::{
    net::UdpSocket,
    sync::{mpsc, watch, Mutex},
};

use crate::{config, protocol::ServerMessage};

const CLIENT_ID_CHARSET: &[u8] = b"1234567890abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const CLIENT_ID_LEN: usize = 6;

enum ClientSink {
    Tcp {
        data: mpsc::Sender<Vec<u8>>,
        close: watch::Sender<bool>,
    },
    Udp {
        socket: Arc<UdpSocket>,
        addr: SocketAddr,
    },
}

enum SendTarget {
    Tcp(mpsc::Sender<Vec<u8>>),
    Udp(Arc<UdpSocket>, SocketAddr),
}

#[derive(Default)]
struct Registry {
    clients: HashMap<String, ClientSink>,
    /// UDP 对端地址 -> 客户端 id，用于把同一来源的数据归到同一个“设备”
    udp_peers: HashMap<SocketAddr, String>,
}

struct PortState {
    port: u16,
    close: watch::Sender<bool>,
}

/// 新建 TCP 客户端时返回给处理任务的通道
pub struct ClientRegistration {
    pub id: String,
    pub data_rx: mpsc::Receiver<Vec<u8>>,
    pub close_tx: watch::Sender<bool>,
    pub close_rx: watch::Receiver<bool>,
}

/// 单个浏览器 WebSocket 会话内的共享状态
pub struct Session {
    events: mpsc::Sender<ServerMessage>,
    shutdown: watch::Sender<bool>,
    shutdown_rx: watch::Receiver<bool>,
    registry: Mutex<Registry>,
    port: Mutex<Option<PortState>>,
}

impl Session {
    pub fn new(events: mpsc::Sender<ServerMessage>) -> Arc<Self> {
        let (shutdown, shutdown_rx) = watch::channel(false);
        Arc::new(Self {
            events,
            shutdown,
            shutdown_rx,
            registry: Mutex::new(Registry::default()),
            port: Mutex::new(None),
        })
    }

    pub fn subscribe_shutdown(&self) -> watch::Receiver<bool> {
        self.shutdown_rx.clone()
    }

    pub fn shutdown_sender(&self) -> watch::Sender<bool> {
        self.shutdown.clone()
    }

    pub async fn shutdown(&self) {
        let _ = self.shutdown.send(true);
    }

    /// 推送事件给浏览器。会话关闭或事件队列已满时不会永久阻塞。
    pub async fn emit(&self, message: ServerMessage) {
        let mut shutdown = self.shutdown_rx.clone();
        if *shutdown.borrow() {
            return;
        }
        tokio::select! {
            _ = self.events.send(message) => {}
            _ = shutdown.changed() => {}
        }
    }

    pub async fn error(&self, msg: impl Into<String>) {
        self.emit(ServerMessage::error(msg)).await;
    }

    pub async fn port(&self) -> Option<u16> {
        self.port.lock().await.as_ref().map(|state| state.port)
    }

    /// 占用会话唯一的临时端口号；已经有端口时返回 false
    pub async fn claim_port(&self, port: u16, close: watch::Sender<bool>) -> bool {
        let mut current = self.port.lock().await;
        if current.is_some() {
            return false;
        }
        *current = Some(PortState { port, close });
        true
    }

    /// 端口监听失败时释放占用，允许重新创建。
    /// 只清除同一个端口，避免误伤期间新建的端口。
    pub async fn release_port(&self, port: u16) {
        let mut current = self.port.lock().await;
        if current.as_ref().is_some_and(|state| state.port == port) {
            *current = None;
        }
    }

    /// 关闭当前端口：取出状态并通知监听任务退出，端口由租约自动释放
    pub async fn close_port(&self) -> Option<u16> {
        let state = self.port.lock().await.take()?;
        let _ = state.close.send(true);
        Some(state.port)
    }

    pub async fn register_tcp_client(&self) -> ClientRegistration {
        let mut registry = self.registry.lock().await;
        let id = unique_client_id(&registry);

        let (data_tx, data_rx) = mpsc::channel(config::CLIENT_CHANNEL_CAPACITY);
        let (close_tx, close_rx) = watch::channel(false);
        registry.clients.insert(
            id.clone(),
            ClientSink::Tcp {
                data: data_tx,
                close: close_tx.clone(),
            },
        );

        ClientRegistration {
            id,
            data_rx,
            close_tx,
            close_rx,
        }
    }

    /// 注册或复用 UDP 对端。达到上限时返回 None，调用方应丢弃该数据报。
    ///
    /// 返回值第二项表示是否为首次出现的对端。
    pub async fn register_udp_peer(
        &self,
        addr: SocketAddr,
        socket: Arc<UdpSocket>,
    ) -> Option<(String, bool)> {
        let mut registry = self.registry.lock().await;

        if let Some(id) = registry.udp_peers.get(&addr) {
            return Some((id.clone(), false));
        }
        if registry.udp_peers.len() >= config::MAX_UDP_PEERS {
            return None;
        }

        let id = unique_client_id(&registry);
        registry
            .clients
            .insert(id.clone(), ClientSink::Udp { socket, addr });
        registry.udp_peers.insert(addr, id.clone());
        Some((id, true))
    }

    /// 向指定客户端发送数据；TCP 写 channel，UDP 直接发送数据报
    pub async fn send_to_client(&self, id: &str, data: Vec<u8>) -> bool {
        let target = {
            let registry = self.registry.lock().await;
            match registry.clients.get(id) {
                Some(ClientSink::Tcp { data, .. }) => Some(SendTarget::Tcp(data.clone())),
                Some(ClientSink::Udp { socket, addr }) => {
                    Some(SendTarget::Udp(socket.clone(), *addr))
                }
                None => None,
            }
        };

        match target {
            Some(SendTarget::Tcp(sender)) => sender.send(data).await.is_ok(),
            Some(SendTarget::Udp(socket, addr)) => socket.send_to(&data, addr).await.is_ok(),
            None => false,
        }
    }

    /// 关闭客户端。TCP 只发关闭信号，由客户端任务发送 closed；
    /// UDP 没有连接，直接移除对端并在这里发送 closed。
    pub async fn close_client(&self, id: &str) {
        let mut removed_udp = false;
        {
            let mut registry = self.registry.lock().await;
            match registry.clients.get(id) {
                Some(ClientSink::Tcp { close, .. }) => {
                    let _ = close.send(true);
                }
                Some(ClientSink::Udp { .. }) => {
                    if let Some(ClientSink::Udp { addr, .. }) = registry.clients.remove(id) {
                        registry.udp_peers.remove(&addr);
                    }
                    removed_udp = true;
                }
                None => {}
            }
        }

        if removed_udp {
            self.emit(ServerMessage::Closed {
                client: id.to_string(),
            })
            .await;
        }
    }

    /// 移除 TCP 客户端并返回它此前是否存在，用于保证 closed 事件只发送一次
    pub async fn remove_client(&self, id: &str) -> bool {
        self.registry.lock().await.clients.remove(id).is_some()
    }

    pub async fn close_all_clients(&self) {
        let registry = std::mem::take(&mut *self.registry.lock().await);
        for (_, sink) in registry.clients {
            if let ClientSink::Tcp { close, .. } = sink {
                let _ = close.send(true);
            }
        }
    }
}

fn unique_client_id(registry: &Registry) -> String {
    loop {
        let candidate = random_client_id();
        if !registry.clients.contains_key(&candidate) {
            return candidate;
        }
    }
}

fn random_client_id() -> String {
    (0..CLIENT_ID_LEN)
        .map(|_| CLIENT_ID_CHARSET[fastrand::usize(..CLIENT_ID_CHARSET.len())] as char)
        .collect()
}
