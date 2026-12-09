use std::{
    fs,
    path::Path,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, SystemTime},
};

use log::{debug, info, warn};
use rcgen::{generate_simple_self_signed, CertifiedKey};
use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    ServerConfig,
};
use tokio::{
    net::{TcpListener, TcpStream},
    select,
    sync::watch,
    time::timeout,
};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::tungstenite::Message;

use crate::{
    config,
    ports::PortLease,
    protocol::ServerMessage,
    session::Session,
    ws_common::{self, WsMessage},
};

#[derive(Clone, PartialEq, Eq)]
struct FileStamp {
    modified: Option<SystemTime>,
    len: u64,
}

struct Cached {
    cert_stamp: Option<FileStamp>,
    key_stamp: Option<FileStamp>,
    config: Arc<ServerConfig>,
}

/// 证书仓库：证书文件更新后自动重新加载，加载失败时继续用上一份。
struct CertStore {
    cert: PathBuf,
    key: PathBuf,
    cached: Mutex<Option<Cached>>,
}

impl CertStore {
    fn new(cert: PathBuf, key: PathBuf) -> Self {
        Self {
            cert,
            key,
            cached: Mutex::new(None),
        }
    }

    /// 返回当前应使用的 TLS 配置。
    ///
    /// 每次握手前检查证书文件的修改时间与大小，变化时重新读取；
    /// 读取失败（例如证书正在被覆盖）时保留旧配置，不影响现有服务。
    fn config(&self) -> Option<Arc<ServerConfig>> {
        let cert_stamp = stamp(&self.cert);
        let key_stamp = stamp(&self.key);

        let mut cached = self
            .cached
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(current) = cached.as_ref() {
            if current.cert_stamp == cert_stamp && current.key_stamp == key_stamp {
                return Some(current.config.clone());
            }
        }

        match load_server_config(&self.cert, &self.key) {
            Ok(config) => {
                if cached.is_some() {
                    info!("wss certificate reloaded from {}", self.cert.display());
                } else {
                    info!("wss certificate loaded from {}", self.cert.display());
                }
                *cached = Some(Cached {
                    cert_stamp,
                    key_stamp,
                    config: config.clone(),
                });
                Some(config)
            }
            Err(err) => {
                if let Some(current) = cached.as_ref() {
                    warn!("wss certificate reload failed ({err}), keep previous certificate");
                    return Some(current.config.clone());
                }
                warn!("wss certificate unavailable ({err}), using self-signed certificate");
                let fallback = Arc::new(build_self_signed().ok()?);
                *cached = Some(Cached {
                    cert_stamp,
                    key_stamp,
                    config: fallback.clone(),
                });
                Some(fallback)
            }
        }
    }
}

fn stamp(path: &Path) -> Option<FileStamp> {
    fs::metadata(path).ok().map(|meta| FileStamp {
        modified: meta.modified().ok(),
        len: meta.len(),
    })
}

fn load_server_config(cert: &Path, key: &Path) -> Result<Arc<ServerConfig>, String> {
    let cert_data = fs::read(cert).map_err(|err| format!("read {}: {err}", cert.display()))?;
    let key_data = fs::read(key).map_err(|err| format!("read {}: {err}", key.display()))?;

    let certs = rustls_pemfile::certs(&mut cert_data.as_slice())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| format!("parse certificate: {err}"))?;
    if certs.is_empty() {
        return Err("no certificate found".to_string());
    }

    let key = rustls_pemfile::private_key(&mut key_data.as_slice())
        .map_err(|err| format!("parse private key: {err}"))?
        .ok_or_else(|| "no private key found".to_string())?;

    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|err| format!("build server config: {err}"))?;
    Ok(Arc::new(config))
}

fn build_self_signed() -> Result<ServerConfig, Box<dyn std::error::Error>> {
    let CertifiedKey { cert, key_pair } =
        generate_simple_self_signed(vec!["localhost".to_string()])?;
    let cert: CertificateDer<'static> = cert.der().clone();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_pair.serialize_der()));

    Ok(ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)?)
}

fn store() -> Arc<CertStore> {
    static STORE: OnceLock<Arc<CertStore>> = OnceLock::new();
    STORE
        .get_or_init(|| {
            Arc::new(CertStore::new(
                config::wss_cert_path(),
                config::wss_key_path(),
            ))
        })
        .clone()
}

/// 占住租约并监听 WSS 端口：先完成 TLS 握手，再做 WebSocket 升级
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
                .error(format!("open wss port {port} failed: {err}"))
                .await;
            return;
        }
    };

    let store = store();
    // 提前触发一次加载，把证书问题暴露在日志里
    store.config();
    session.emit(ServerMessage::port(port, "wss")).await;
    info!("wss port {port} listening");

    let mut shutdown = session.subscribe_shutdown();
    if *shutdown.borrow() || *close_rx.borrow() {
        return;
    }

    loop {
        select! {
            result = listener.accept() => match result {
                Ok((socket, addr)) => {
                    let store = store.clone();
                    let session = session.clone();
                    tokio::spawn(async move {
                        handle_connection(session, store, socket, addr).await;
                    });
                }
                Err(err) => {
                    warn!("wss accept on port {port} failed: {err}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
            _ = shutdown.changed() => break,
            _ = close_rx.changed() => break,
        }
    }
    info!("wss port {port} stopped");
}

async fn handle_connection(
    session: Arc<Session>,
    store: Arc<CertStore>,
    socket: TcpStream,
    addr: std::net::SocketAddr,
) {
    let Some(config) = store.config() else {
        debug!("wss rejected {addr}: no usable certificate");
        return;
    };
    let acceptor = TlsAcceptor::from(config);

    let upgrade = timeout(
        Duration::from_secs(config::TLS_HANDSHAKE_TIMEOUT_SECS),
        async move {
            let stream = acceptor
                .accept(socket)
                .await
                .map_err(|err| err.to_string())?;
            tokio_tungstenite::accept_async(stream)
                .await
                .map_err(|err| err.to_string())
        },
    )
    .await;

    match upgrade {
        Ok(Ok(websocket)) => {
            ws_common::run_device(session, websocket, addr.to_string()).await;
        }
        Ok(Err(err)) => debug!("wss handshake with {addr} failed: {err}"),
        Err(_) => debug!("wss handshake with {addr} timed out"),
    }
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
        match self {
            Message::Text(text) => text.as_bytes(),
            Message::Binary(data) => data,
            Message::Ping(data) => data,
            Message::Pong(data) => data,
            _ => &[],
        }
    }

    fn text_frame(data: String) -> Self {
        Message::text(data)
    }

    fn binary_frame(data: Vec<u8>) -> Self {
        Message::binary(data)
    }

    fn pong_frame(payload: Vec<u8>) -> Self {
        Message::Pong(payload.into())
    }

    fn close_frame() -> Self {
        Message::Close(None)
    }
}
