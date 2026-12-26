use std::{error::Error, fmt, io, net::SocketAddr};

#[derive(Debug)]
pub enum TransportError {
    Bind(io::Error),
    LocalAddress(io::Error),
    Accept(io::Error),
    NonLoopbackPeer(SocketAddr),
    HandshakeTimeout,
    Handshake(tokio_tungstenite::tungstenite::Error),
    Receive(tokio_tungstenite::tungstenite::Error),
    Send(tokio_tungstenite::tungstenite::Error),
    MessageTooLarge { actual: usize, maximum: usize },
    UnsupportedMessage,
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bind(error) => {
                write!(formatter, "failed to bind local WebSocket server: {error}")
            }
            Self::LocalAddress(error) => {
                write!(formatter, "failed to read local WebSocket address: {error}")
            }
            Self::Accept(error) => {
                write!(
                    formatter,
                    "failed to accept local WebSocket connection: {error}"
                )
            }
            Self::NonLoopbackPeer(address) => {
                write!(formatter, "refused non-loopback WebSocket peer: {address}")
            }
            Self::HandshakeTimeout => {
                write!(formatter, "WebSocket handshake timed out")
            }
            Self::Handshake(error) => {
                write!(formatter, "WebSocket handshake failed: {error}")
            }
            Self::Receive(error) => {
                write!(formatter, "failed to receive WebSocket message: {error}")
            }
            Self::Send(error) => {
                write!(formatter, "failed to send WebSocket message: {error}")
            }
            Self::MessageTooLarge { actual, maximum } => {
                write!(
                    formatter,
                    "WebSocket message is too large: {actual} bytes, maximum is {maximum}"
                )
            }
            Self::UnsupportedMessage => {
                write!(formatter, "unsupported WebSocket message type")
            }
        }
    }
}

impl Error for TransportError {}
