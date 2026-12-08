use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use log::{debug, info, warn};
use rcgen::{generate_simple_self_signed, CertifiedKey};
use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    ServerConfig,
};
use tokio::{net::TcpListener, select, sync::watch, time::timeout};
use tokio_rustls::TlsAcceptor;

use crate::{config, ports::PortLease, protocol::ServerMessage, session::Session, tcp};

static ACCEPTOR: OnceLock<Option<TlsAcceptor>> = OnceLock::new();

/// 进程内只生成一次自签名证书，所有 TLS 端口共用
fn acceptor() -> Option<TlsAcceptor> {
    ACCEPTOR
        .get_or_init(|| match build_acceptor() {
            Ok(acceptor) => Some(acceptor),
            Err(err) => {
                warn!("tls init failed: {err}");
                None
            }
        })
        .clone()
}

fn build_acceptor() -> Result<TlsAcceptor, Box<dyn std::error::Error>> {
    let CertifiedKey { cert, key_pair } =
        generate_simple_self_signed(vec!["localhost".to_string()])?;
    let cert: CertificateDer<'static> = cert.der().clone();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_pair.serialize_der()));

    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// 占住租约并监听 TLS 端口，握手成功后复用 TCP 的连接处理逻辑
pub async fn run_listener(
    session: Arc<Session>,
    lease: PortLease,
    mut close_rx: watch::Receiver<bool>,
) {
    let port = lease.port();
    let Some(acceptor) = acceptor() else {
        session.release_port(port).await;
        session.error("tls init failed").await;
        return;
    };

    let listener = match TcpListener::bind((config::tcp_bind_address(), port)).await {
        Ok(listener) => listener,
        Err(err) => {
            session.release_port(port).await;
            session
                .error(format!("open tls port {port} failed: {err}"))
                .await;
            return;
        }
    };
    session.emit(ServerMessage::port(port, "tls")).await;
    info!("tls port {port} listening");

    let mut shutdown = session.subscribe_shutdown();
    if *shutdown.borrow() || *close_rx.borrow() {
        return;
    }

    loop {
        select! {
            result = listener.accept() => match result {
                Ok((socket, addr)) => {
                    let acceptor = acceptor.clone();
                    let session = session.clone();
                    tokio::spawn(async move {
                        let handshake = timeout(
                            Duration::from_secs(config::TLS_HANDSHAKE_TIMEOUT_SECS),
                            acceptor.accept(socket),
                        )
                        .await;
                        match handshake {
                            Ok(Ok(stream)) => {
                                tcp::run_connection(session, stream, addr.to_string()).await;
                            }
                            Ok(Err(err)) => {
                                debug!("tls handshake with {addr} failed: {err}");
                            }
                            Err(_) => {
                                debug!("tls handshake with {addr} timed out");
                            }
                        }
                    });
                }
                Err(err) => {
                    warn!("tls accept on port {port} failed: {err}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
            _ = shutdown.changed() => break,
            _ = close_rx.changed() => break,
        }
    }
    info!("tls port {port} stopped");
}
