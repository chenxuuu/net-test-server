use std::{collections::HashMap, sync::Arc};

use tokio::sync::{mpsc, watch, Mutex};

use crate::{config, protocol::ServerMessage};

const CLIENT_ID_CHARSET: &[u8] = b"1234567890abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const CLIENT_ID_LEN: usize = 6;

/// 已注册 TCP 客户端的控制句柄
struct ClientHandle {
    data: mpsc::Sender<Vec<u8>>,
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
    clients: Mutex<HashMap<String, ClientHandle>>,
    port: Mutex<Option<u16>>,
}

impl Session {
    pub fn new(events: mpsc::Sender<ServerMessage>) -> Arc<Self> {
        let (shutdown, shutdown_rx) = watch::channel(false);
        Arc::new(Self {
            events,
            shutdown,
            shutdown_rx,
            clients: Mutex::new(HashMap::new()),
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
        *self.port.lock().await
    }

    /// 占用会话唯一的 TCP 端口号；已经有端口时返回 false
    pub async fn claim_port(&self, port: u16) -> bool {
        let mut current = self.port.lock().await;
        if current.is_some() {
            return false;
        }
        *current = Some(port);
        true
    }

    /// 端口监听失败时释放占用，允许重新创建
    pub async fn release_port(&self) {
        *self.port.lock().await = None;
    }

    pub async fn register_client(&self) -> ClientRegistration {
        let mut clients = self.clients.lock().await;
        let id = loop {
            let candidate = random_client_id();
            if !clients.contains_key(&candidate) {
                break candidate;
            }
        };

        let (data_tx, data_rx) = mpsc::channel(config::CLIENT_CHANNEL_CAPACITY);
        let (close_tx, close_rx) = watch::channel(false);
        clients.insert(
            id.clone(),
            ClientHandle {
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

    /// 向指定客户端发送数据，客户端不存在或写任务已退出时返回 false
    pub async fn send_to_client(&self, id: &str, data: Vec<u8>) -> bool {
        let sender = self.clients.lock().await.get(id).map(|c| c.data.clone());
        match sender {
            Some(sender) => sender.send(data).await.is_ok(),
            None => false,
        }
    }

    pub async fn close_client(&self, id: &str) {
        let sender = self.clients.lock().await.get(id).map(|c| c.close.clone());
        if let Some(sender) = sender {
            let _ = sender.send(true);
        }
    }

    /// 移除客户端并返回它此前是否存在，用于保证 closed 事件只发送一次
    pub async fn remove_client(&self, id: &str) -> bool {
        self.clients.lock().await.remove(id).is_some()
    }

    pub async fn close_all_clients(&self) {
        let clients = std::mem::take(&mut *self.clients.lock().await);
        for (_, client) in clients {
            let _ = client.close.send(true);
        }
    }
}

fn random_client_id() -> String {
    (0..CLIENT_ID_LEN)
        .map(|_| CLIENT_ID_CHARSET[fastrand::usize(..CLIENT_ID_CHARSET.len())] as char)
        .collect()
}
