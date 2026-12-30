use std::net::{Ipv4Addr, SocketAddr};

use tokio::{net::TcpListener, time::timeout};
use tokio_tungstenite::{accept_async_with_config, tungstenite::protocol::WebSocketConfig};

use crate::{LocalServerConnection, TransportError, TransportLimits};

pub struct LocalServer {
    listener: TcpListener,
    limits: TransportLimits,
}

impl LocalServer {
    pub async fn bind(limits: TransportLimits) -> Result<Self, TransportError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(TransportError::Bind)?;

        Ok(Self { listener, limits })
    }

    pub fn address(&self) -> Result<SocketAddr, TransportError> {
        self.listener
            .local_addr()
            .map_err(TransportError::LocalAddress)
    }

    pub async fn accept(&self) -> Result<LocalServerConnection, TransportError> {
        let (stream, peer_address) = self
            .listener
            .accept()
            .await
            .map_err(TransportError::Accept)?;

        if !peer_address.ip().is_loopback() {
            return Err(TransportError::NonLoopbackPeer(peer_address));
        }

        let configuration = WebSocketConfig::default()
            .max_message_size(Some(self.limits.max_message_bytes))
            .max_frame_size(Some(self.limits.max_frame_bytes));

        let socket = timeout(
            self.limits.handshake_timeout,
            accept_async_with_config(stream, Some(configuration)),
        )
        .await
        .map_err(|_| TransportError::HandshakeTimeout)?
        .map_err(TransportError::Handshake)?;

        Ok(LocalServerConnection::new(socket, self.limits))
    }
}
