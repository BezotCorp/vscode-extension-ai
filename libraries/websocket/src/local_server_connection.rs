use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{Bytes, Message, Utf8Bytes},
};

use crate::{TransportError, TransportLimits};

pub struct LocalServerConnection {
    socket: WebSocketStream<TcpStream>,
    limits: TransportLimits,
}

impl LocalServerConnection {
    pub(crate) fn new(socket: WebSocketStream<TcpStream>, limits: TransportLimits) -> Self {
        Self { socket, limits }
    }

    pub async fn receive(&mut self) -> Result<Option<Vec<u8>>, TransportError> {
        loop {
            let Some(message) = self.socket.next().await else {
                return Ok(None);
            };

            match message.map_err(TransportError::Receive)? {
                Message::Text(payload) => {
                    return Ok(Some(payload.as_bytes().to_vec()));
                }
                Message::Binary(payload) => {
                    return Ok(Some(payload.to_vec()));
                }
                Message::Ping(payload) => {
                    self.socket
                        .send(Message::Pong(payload))
                        .await
                        .map_err(TransportError::Send)?;
                }
                Message::Pong(_) => {}
                Message::Close(_) => {
                    // Reading again sends the queued reply; a peer already gone
                    // changes nothing.
                    let _ = self.socket.next().await;

                    return Ok(None);
                }
                Message::Frame(_) => {
                    return Err(TransportError::UnsupportedMessage);
                }
            }
        }
    }

    pub async fn send_text(&mut self, payload: String) -> Result<(), TransportError> {
        self.ensure_outgoing_size(payload.len())?;

        self.socket
            .send(Message::Text(Utf8Bytes::from(payload)))
            .await
            .map_err(TransportError::Send)
    }

    pub async fn send_binary(&mut self, payload: Vec<u8>) -> Result<(), TransportError> {
        self.ensure_outgoing_size(payload.len())?;

        self.socket
            .send(Message::Binary(Bytes::from(payload)))
            .await
            .map_err(TransportError::Send)
    }

    pub async fn close(&mut self) -> Result<(), TransportError> {
        self.socket.close(None).await.map_err(TransportError::Send)
    }

    fn ensure_outgoing_size(&self, actual: usize) -> Result<(), TransportError> {
        if actual <= self.limits.max_message_bytes {
            return Ok(());
        }

        Err(TransportError::MessageTooLarge {
            actual,
            maximum: self.limits.max_message_bytes,
        })
    }
}
