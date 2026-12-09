use std::{net::SocketAddr, sync::Arc};

use log::info;
use tokio::{net::TcpListener, select, sync::watch};
use warp::ws::{Message, WebSocket};
use warp::Filter;

use crate::{
    config,
    ports::PortLease,
    protocol::ServerMessage,
    session::Session,
    ws_common::{self, WsMessage},
};

/// 占住租约并监听 WS 端口，设备以 WebSocket 客户端身份连入。
///
/// 设备连上任意路径都会被接受，握手完成后交给 ws_common::run_device 处理。
pub async fn run_listener(
    session: Arc<Session>,
    lease: PortLease,
    mut close_rx: watch::Receiver<bool>,
) {
    let port = lease.port();
    let listener = match TcpListener::bind((config::tcp_bind_address(), port)).await {
        Ok(listener) => listener,
        Err(err) => {
            session.release_port(port).await;
            session
                .error(format!("open ws port {port} failed: {err}"))
                .await;
            return;
        }
    };

    let route_session = session.clone();
    let route = warp::addr::remote().and(warp::ws()).map(
        move |addr: Option<SocketAddr>, ws: warp::ws::Ws| {
            let session = route_session.clone();
            ws.on_upgrade(move |socket| handle_device(session, socket, addr))
        },
    );

    session.emit(ServerMessage::port(port, "ws")).await;
    info!("ws port {port} listening");

    let mut shutdown = session.subscribe_shutdown();
    if *shutdown.borrow() || *close_rx.borrow() {
        return;
    }

    // 服务只负责接受连接，已建立的连接由各自的设备任务处理，
    // 关闭端口时会由 close_all_clients 通知它们退出。
    let server = warp::serve(route).incoming(listener).run();
    tokio::pin!(server);
    select! {
        _ = &mut server => {}
        _ = shutdown.changed() => {}
        _ = close_rx.changed() => {}
    }
    info!("ws port {port} stopped");
}

async fn handle_device(session: Arc<Session>, websocket: WebSocket, addr: Option<SocketAddr>) {
    let addr = addr.map(|addr| addr.to_string()).unwrap_or_default();
    ws_common::run_device(session, websocket, addr).await;
}

impl WsMessage for Message {
    fn is_text(&self) -> bool {
        Message::is_text(self)
    }

    fn is_binary(&self) -> bool {
        Message::is_binary(self)
    }

    fn is_ping(&self) -> bool {
        Message::is_ping(self)
    }

    fn is_close(&self) -> bool {
        Message::is_close(self)
    }

    fn payload_bytes(&self) -> &[u8] {
        self.as_bytes()
    }

    fn text_frame(data: String) -> Self {
        Message::text(data)
    }

    fn binary_frame(data: Vec<u8>) -> Self {
        Message::binary(data)
    }

    fn pong_frame(payload: Vec<u8>) -> Self {
        Message::pong(payload)
    }

    fn close_frame() -> Self {
        Message::close()
    }
}
