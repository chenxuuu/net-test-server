use std::sync::Arc;

use log::{debug, info, warn};
use tokio::{net::UdpSocket, select, sync::watch, time::Duration};

use crate::{config, hex, ports::PortLease, protocol::ServerMessage, session::Session};

/// 占住租约并监听 UDP 端口，直到会话关闭
pub async fn run_listener(
    session: Arc<Session>,
    lease: PortLease,
    mut close_rx: watch::Receiver<bool>,
) {
    let port = lease.port();
    let socket = match UdpSocket::bind((config::udp_bind_address(), port)).await {
        Ok(socket) => Arc::new(socket),
        Err(err) => {
            session.release_port(port).await;
            session
                .error(format!("open udp port {port} failed: {err}"))
                .await;
            return;
        }
    };
    session.emit(ServerMessage::port(port, "udp")).await;
    info!("udp port {port} listening");

    let mut shutdown = session.subscribe_shutdown();
    if *shutdown.borrow() || *close_rx.borrow() {
        return;
    }

    let mut buf = vec![0u8; config::UDP_READ_BUFFER];
    loop {
        select! {
            result = socket.recv_from(&mut buf) => match result {
                Ok((len, addr)) => {
                    let Some((client, is_new)) = session
                        .register_udp_peer(addr, socket.clone())
                        .await
                    else {
                        debug!("udp peer limit reached, drop packet from {addr}");
                        continue;
                    };

                    if is_new {
                        session
                            .emit(ServerMessage::Connected {
                                client: client.clone(),
                                addr: addr.to_string(),
                            })
                            .await;
                    }

                    session
                        .emit(ServerMessage::data(client, hex::encode(&buf[..len])))
                        .await;
                }
                Err(err) => {
                    warn!("udp recv on port {port} failed: {err}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
            _ = shutdown.changed() => break,
            _ = close_rx.changed() => break,
        }
    }
    info!("udp port {port} stopped");
}
