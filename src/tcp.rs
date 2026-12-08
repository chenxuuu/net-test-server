use std::sync::Arc;

use log::{debug, info, warn};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpListener,
    select,
    sync::{mpsc, watch},
    time::Duration,
};

use crate::{config, hex, ports::PortLease, protocol::ServerMessage, session::Session};

/// 占住租约并监听端口，直到会话关闭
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
                .error(format!("open port {port} failed: {err}"))
                .await;
            return;
        }
    };
    session.emit(ServerMessage::port(port, "tcp")).await;
    info!("tcp port {port} listening");

    let mut shutdown = session.subscribe_shutdown();
    if *shutdown.borrow() || *close_rx.borrow() {
        return;
    }

    loop {
        select! {
            result = listener.accept() => match result {
                Ok((socket, addr)) => {
                    tokio::spawn(run_connection(session.clone(), socket, addr.to_string()));
                }
                Err(err) => {
                    warn!("tcp accept on port {port} failed: {err}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
            _ = shutdown.changed() => break,
            _ = close_rx.changed() => break,
        }
    }
    info!("tcp port {port} stopped");
}

/// 处理单个 TCP / TLS 客户端：读方向推给浏览器，写方向消费浏览器下发的数据
pub async fn run_connection<S>(session: Arc<Session>, stream: S, addr: String)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let registration = session.register_tcp_client().await;
    let id = registration.id;
    let data_rx = registration.data_rx;
    let close_tx = registration.close_tx;
    let mut close_rx = registration.close_rx;

    session
        .emit(ServerMessage::Connected {
            client: id.clone(),
            addr: addr.clone(),
        })
        .await;
    info!("client {id} connected from {addr}");

    let (mut reader, writer) = tokio::io::split(stream);
    let writer_id = id.clone();
    let writer_close_tx = close_tx.clone();
    let writer_close_rx = close_rx.clone();
    let writer_task = tokio::spawn(async move {
        write_loop(writer_id, writer, data_rx, writer_close_rx).await;
        let _ = writer_close_tx.send(true);
    });

    let mut shutdown = session.subscribe_shutdown();
    let mut buf = vec![0u8; config::TCP_READ_BUFFER];

    if !*shutdown.borrow() {
        loop {
            select! {
                result = reader.read(&mut buf) => match result {
                    Ok(0) => break,
                    Ok(n) => {
                        session
                            .emit(ServerMessage::data(id.clone(), hex::encode(&buf[..n])))
                            .await;
                    }
                    Err(err) => {
                        debug!("client {id} read failed: {err}");
                        break;
                    }
                },
                _ = close_rx.changed() => break,
                _ = shutdown.changed() => break,
            }
        }
    }

    let _ = close_tx.send(true);
    writer_task.abort();

    if session.remove_client(&id).await {
        session
            .emit(ServerMessage::Closed { client: id.clone() })
            .await;
    }
    info!("client {id} disconnected");
}

async fn write_loop<W>(
    client_id: String,
    mut writer: W,
    mut data_rx: mpsc::Receiver<Vec<u8>>,
    mut close_rx: watch::Receiver<bool>,
) where
    W: AsyncWrite + Unpin,
{
    loop {
        select! {
            message = data_rx.recv() => match message {
                Some(data) => {
                    if let Err(err) = writer.write_all(&data).await {
                        debug!("client {client_id} write failed: {err}");
                        break;
                    }
                }
                None => break,
            },
            _ = close_rx.changed() => break,
        }
    }
    let _ = writer.shutdown().await;
}
