use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use log::{debug, info, warn};
use serde_json::Value;
use tokio::sync::{mpsc, watch};
use warp::ws::{Message, WebSocket};

use crate::{
    config, hex,
    ports::PortAllocator,
    protocol::{CloseClient, CreatePort, SendData, ServerMessage},
    session::Session,
    tcp, tls, udp, ws_device, wss,
};

/// 每个浏览器 WebSocket 连接对应一个独立会话：
/// 一个事件转发任务 + 一个 TCP/UDP 监听端口 + 若干设备任务/对端
pub async fn handle(websocket: WebSocket, ports: PortAllocator) {
    let (mut sink, mut stream) = websocket.split();
    let (events_tx, mut events_rx) = mpsc::channel(config::EVENT_CHANNEL_CAPACITY);
    let session = Session::new(events_tx);

    // 转发任务：会话事件 -> WebSocket；退出时通知整个会话关闭
    let mut forwarder_shutdown = session.subscribe_shutdown();
    let forwarder_shutdown_tx = session.shutdown_sender();
    let forwarder = tokio::spawn(async move {
        loop {
            tokio::select! {
                event = events_rx.recv() => {
                    let Some(event) = event else { break };
                    match serde_json::to_string(&event) {
                        Ok(text) => {
                            if let Err(err) = sink.send(Message::text(text)).await {
                                debug!("websocket send failed: {err}");
                                break;
                            }
                        }
                        Err(err) => warn!("serialize server message failed: {err}"),
                    }
                }
                _ = forwarder_shutdown.changed() => break,
            }
        }
        let _ = forwarder_shutdown_tx.send(true);
    });

    // 接收任务：只处理文本帧，其余帧忽略
    let mut shutdown = session.subscribe_shutdown();
    if !*shutdown.borrow() {
        loop {
            tokio::select! {
                message = stream.next() => {
                    let Some(message) = message else { break };
                    match message {
                        Ok(message) if message.is_text() => {
                            if let Ok(text) = message.to_str() {
                                handle_text(&session, &ports, text).await;
                            }
                        }
                        Ok(_) => {}
                        Err(err) => {
                            debug!("websocket receive failed: {err}");
                            break;
                        }
                    }
                }
                _ = shutdown.changed() => break,
            }
        }
    }

    info!("websocket session closed");
    session.shutdown().await;
    session.close_all_clients().await;
    // 对端可能已经不可达，强制结束转发任务，避免卡在写 WebSocket 上
    forwarder.abort();
    let _ = forwarder.await;
}

async fn handle_text(session: &Arc<Session>, ports: &PortAllocator, text: &str) {
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(err) => {
            debug!("ignore malformed websocket message: {err}");
            return;
        }
    };

    // 没有 action 的消息视为心跳（前端每 30 秒发送 {}）
    let Some(action) = value.get("action").and_then(Value::as_str) else {
        return;
    };

    match action {
        "newp" => match serde_json::from_str::<CreatePort>(text) {
            Ok(command) => create_port(session, ports, command).await,
            Err(_) => session.error("invalid newp command").await,
        },
        "sendc" => match serde_json::from_str::<SendData>(text) {
            Ok(command) => send_data(session, command).await,
            Err(_) => session.error("invalid sendc command").await,
        },
        "closec" => match serde_json::from_str::<CloseClient>(text) {
            Ok(command) => session.close_client(&command.client).await,
            Err(_) => session.error("invalid closec command").await,
        },
        "closep" => close_port(session).await,
        other => debug!("ignore unknown action: {other}"),
    }
}

async fn create_port(session: &Arc<Session>, ports: &PortAllocator, command: CreatePort) {
    let kind = match command.kind.as_deref() {
        None | Some("tcp") => "tcp",
        Some("udp") => "udp",
        Some("tls") => "tls",
        Some("ws") => "ws",
        Some("wss") => "wss",
        Some(other) => {
            session
                .error(format!("unsupported port type: {other}"))
                .await;
            return;
        }
    };

    if let Some(port) = session.port().await {
        session.error(format!("port {port} already created")).await;
        return;
    }

    let Some(lease) = ports.allocate() else {
        session.error("no more free ports").await;
        return;
    };

    let (close_tx, close_rx) = watch::channel(false);
    let port = lease.port();
    if !session.claim_port(port, close_tx).await {
        // 租约随函数返回自动释放
        session.error("port already created").await;
        return;
    }
    match kind {
        "udp" => tokio::spawn(udp::run_listener(session.clone(), lease, close_rx)),
        "tls" => tokio::spawn(tls::run_listener(session.clone(), lease, close_rx)),
        "ws" => tokio::spawn(ws_device::run_listener(session.clone(), lease, close_rx)),
        "wss" => tokio::spawn(wss::run_listener(session.clone(), lease, close_rx)),
        _ => tokio::spawn(tcp::run_listener(session.clone(), lease, close_rx)),
    };
}

/// 关闭当前端口：先通知浏览器，再断开所有设备；监听任务退出后端口租约归还
async fn close_port(session: &Arc<Session>) {
    let Some(port) = session.close_port().await else {
        return;
    };
    session.emit(ServerMessage::port_closed(port)).await;
    session.close_all_clients().await;
}

async fn send_data(session: &Arc<Session>, command: SendData) {
    let payload = if command.hex {
        match hex::decode(&command.data) {
            Some(data) => data,
            None => {
                session.error("hex decode error").await;
                return;
            }
        }
    } else {
        command.data.into_bytes()
    };

    if !session.send_to_client(&command.client, payload).await {
        debug!("send to unknown client: {}", command.client);
    }
}
