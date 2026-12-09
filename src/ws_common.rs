use std::{fmt::Display, sync::Arc};

use futures_util::{Sink, SinkExt, Stream, StreamExt};
use log::{debug, info};

use crate::{hex, protocol::ServerMessage, session::Session};

/// WebSocket 消息的最小抽象，让 warp（WS 设备）与 tungstenite（WSS 设备）共用处理逻辑
pub trait WsMessage: Sized {
    fn is_text(&self) -> bool;
    fn is_binary(&self) -> bool;
    fn is_ping(&self) -> bool;
    fn is_close(&self) -> bool;
    fn payload_bytes(&self) -> &[u8];
    fn text_frame(data: String) -> Self;
    fn binary_frame(data: Vec<u8>) -> Self;
    fn pong_frame(payload: Vec<u8>) -> Self;
    fn close_frame() -> Self;
}

/// 处理一个已完成升级的 WebSocket 设备连接。
///
/// 设备发来的文本帧与二进制帧都转 hex 推给浏览器；浏览器下发的数据
/// 按 UTF-8 是否合法选择文本帧或二进制帧，payload 字节不改变。
pub async fn run_device<S, M, E>(session: Arc<Session>, socket: S, addr: String)
where
    M: WsMessage,
    E: Display,
    S: Sink<M, Error = E> + Stream<Item = Result<M, E>> + Send + 'static,
{
    let registration = session.register_tcp_client().await;
    let id = registration.id;
    let mut data_rx = registration.data_rx;
    let close_tx = registration.close_tx;
    let mut close_rx = registration.close_rx;

    session
        .emit(ServerMessage::Connected {
            client: id.clone(),
            addr: addr.clone(),
        })
        .await;
    info!("ws client {id} connected from {addr}");

    let (mut sink, mut stream) = socket.split();
    let mut shutdown = session.subscribe_shutdown();

    if !*shutdown.borrow() {
        loop {
            tokio::select! {
                message = stream.next() => match message {
                    Some(Ok(message)) => {
                        if message.is_text() || message.is_binary() {
                            session
                                .emit(ServerMessage::data(id.clone(), hex::encode(message.payload_bytes())))
                                .await;
                        } else if message.is_ping() {
                            let payload = message.payload_bytes().to_vec();
                            if sink.send(M::pong_frame(payload)).await.is_err() {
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
                            Ok(text) => M::text_frame(text.to_owned()),
                            Err(_) => M::binary_frame(bytes),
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
    let _ = sink.send(M::close_frame()).await;

    if session.remove_client(&id).await {
        session
            .emit(ServerMessage::Closed { client: id.clone() })
            .await;
    }
    info!("ws client {id} disconnected");
}
