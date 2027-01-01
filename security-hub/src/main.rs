mod acceptor;
mod session;

use std::sync::Arc;

use tokio::{sync::Semaphore, task::JoinSet};
use websocket::{LocalServer, TransportLimits};

use crate::acceptor::Acceptor;

/* A handshake runs inside `accept`: several acceptors keep a stalled one from delaying others. */
const ACCEPTORS: usize = 8;
const MAX_CONNECTIONS: usize = 64;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = Arc::new(LocalServer::bind(TransportLimits::default()).await?);

    println!("{}", server.address()?);

    let mut acceptors = JoinSet::new();
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));

    for _ in 0..ACCEPTORS {
        acceptors.spawn(Acceptor::new(Arc::clone(&server), Arc::clone(&slots)).run());
    }

    while let Some(outcome) = acceptors.join_next().await {
        outcome?;
    }

    Ok(())
}
