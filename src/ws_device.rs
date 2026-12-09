use std::{net::SocketAddr, sync::Arc};

use futures_util::{SinkExt, StreamExt};
use log::{debug, info};
use tokio::{
    net::TcpListener,
    select,
    sync::{mpsc, watch},
};
use warp::ws::{Message, WebSocket};
use warp::Filter;

use crate::{config, hex, ports::PortLease, protocol::ServerMessage, session::Session};

/// 占住租约并监听 WS 端口，设备以 WebSocket 客户端身份连入
///
/// 设备连上任意路径都会被接受，握手成功后行为与 TCP 一致：
/// 收到的文本/二进制帧转 hex 推给浏览器，浏览器下发的数据按 UTF-8
/// 是否合法选择文本帧或二进制帧（payload 字节不变）。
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

    let registration = session.register_tcp_client().await;
    let id = registration.id;
    let mut data_rx: mpsc::Receiver<Vec<u8>> = registration.data_rx;
    let close_tx = registration.close_tx;
    let mut close_rx = registration.close_rx;

    session
        .emit(ServerMessage::Connected {
            client: id.clone(),
            addr: addr.clone(),
        })
        .await;
    info!("ws client {id} connected from {addr}");

    let (mut sink, mut stream) = websocket.split();
    let mut shutdown = session.subscribe_shutdown();

    if !*shutdown.borrow() {
        loop {
            select! {
                message = stream.next() => match message {
                    Some(Ok(message)) => {
                        if message.is_text() || message.is_binary() {
                            let bytes = message.as_bytes();
                            session
                                .emit(ServerMessage::data(id.clone(), hex::encode(bytes)))
                                .await;
                        } else if message.is_ping() {
                            let payload = message.as_bytes().to_vec();
                            if sink.send(Message::pong(payload)).await.is_err() {
                                break;
                            }
                        } else if message.is_close() {
                            break;
                        }
                    }
                    Some(Err(err)) => {
                        debug!("ws client {id} receive failed: {err}");
                        break;
                    }
                    None => break,
                },
                data = data_rx.recv() => match data {
                    Some(bytes) => {
                        let message = match std::str::from_utf8(&bytes) {
                            Ok(text) => Message::text(text.to_owned()),
                            Err(_) => Message::binary(bytes),
                        };
                        if let Err(err) = sink.send(message).await {
                            debug!("ws client {id} send failed: {err}");
                            break;
                        }
                    }
                    None => break,
                },
                _ = close_rx.changed() => break,
                _ = shutdown.changed() => break,
            }
        }
    }

    let _ = close_tx.send(true);
    let _ = sink.send(Message::close()).await;

    if session.remove_client(&id).await {
        session
            .emit(ServerMessage::Closed { client: id.clone() })
            .await;
    }
    info!("ws client {id} disconnected");
}
