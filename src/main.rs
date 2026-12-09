mod config;
mod hex;
mod ports;
mod protocol;
mod session;
mod tcp;
mod tls;
mod udp;
mod ws;
mod ws_common;
mod ws_device;
mod wss;

use log::info;
use warp::Filter;

use crate::ports::PortAllocator;

#[tokio::main]
async fn main() {
    pretty_env_logger::init();

    let static_dir = config::static_dir();
    let ports = PortAllocator::new(config::TCP_PORT_RANGE);

    let websocket = warp::path!("ws" / "netlab")
        .and(warp::ws())
        .and(warp::any().map(move || ports.clone()))
        .map(|websocket: warp::ws::Ws, ports: PortAllocator| {
            websocket.on_upgrade(move |socket| ws::handle(socket, ports))
        });

    let routes = websocket.or(warp::fs::dir(static_dir.clone()));

    let bind_address = config::http_bind_address();
    let http_port = config::http_port();
    info!("static files: {static_dir}");
    info!("listening on {bind_address}:{http_port} (websocket path /ws/netlab)");
    warp::serve(routes).run((bind_address, http_port)).await;
}
