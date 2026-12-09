use serde::{Deserialize, Serialize};

/// 服务端推送给浏览器的消息，序列化为 `{"action": "...", ...}`
#[derive(Debug, Serialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum ServerMessage {
    Port {
        port: u16,
        #[serde(rename = "type")]
        kind: String,
    },
    #[serde(rename = "port_closed")]
    PortClosed {
        port: u16,
    },
    Connected {
        client: String,
        addr: String,
    },
    Closed {
        client: String,
    },
    Data {
        client: String,
        data: String,
        hex: bool,
    },
    Error {
        msg: String,
    },
}

impl ServerMessage {
    /// 端口创建成功，kind 为 tcp、udp、tls、ws 或 wss
    pub fn port(port: u16, kind: &str) -> Self {
        Self::Port {
            port,
            kind: kind.to_string(),
        }
    }

    /// 端口已关闭
    pub fn port_closed(port: u16) -> Self {
        Self::PortClosed { port }
    }

    /// TCP / UDP 数据统一以十六进制下发
    pub fn data(client: impl Into<String>, data: impl Into<String>) -> Self {
        Self::Data {
            client: client.into(),
            data: data.into(),
            hex: true,
        }
    }

    pub fn error(msg: impl Into<String>) -> Self {
        Self::Error { msg: msg.into() }
    }
}

/// 浏览器请求创建 TCP 端口
#[derive(Debug, Deserialize)]
pub struct CreatePort {
    /// tcp / udp / tls / ws / wss，缺省时按 tcp 处理
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

/// 浏览器请求向指定客户端发送数据
#[derive(Debug, Deserialize)]
pub struct SendData {
    pub client: String,
    pub data: String,
    #[serde(default)]
    pub hex: bool,
}

/// 浏览器请求断开指定客户端
#[derive(Debug, Deserialize)]
pub struct CloseClient {
    pub client: String,
}
