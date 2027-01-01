use std::{sync::Arc, time::Duration};

use tokio::{sync::Semaphore, time::sleep};
use websocket::{LocalServer, TransportError};

use crate::session::Session;

/* Lets a shortage of system resources clear before accepting again. */
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

pub(crate) struct Acceptor {
    server: Arc<LocalServer>,
    slots: Arc<Semaphore>,
}

impl Acceptor {
    pub(crate) fn new(server: Arc<LocalServer>, slots: Arc<Semaphore>) -> Self {
        Self { server, slots }
    }

    pub(crate) async fn run(self) {
        loop {
            let Ok(slot) = Arc::clone(&self.slots).acquire_owned().await else {
                return;
            };

            match self.server.accept().await {
                Ok(connection) => {
                    tokio::spawn(async move {
                        let _slot = slot;
                        Session::new(connection).serve().await;
                    });
                }
                Err(error) => {
                    eprintln!("security-hub refused a connection: {error}");

                    if matches!(error, TransportError::Accept(_)) {
                        sleep(ACCEPT_RETRY_DELAY).await;
                    }
                }
            }
        }
    }
}
