use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TransportLimits {
    pub max_message_bytes: usize,
    pub max_frame_bytes: usize,
    pub handshake_timeout: Duration,
}

impl Default for TransportLimits {
    fn default() -> Self {
        Self {
            max_message_bytes: 1024 * 1024,
            max_frame_bytes: 256 * 1024,
            handshake_timeout: Duration::from_secs(5),
        }
    }
}
