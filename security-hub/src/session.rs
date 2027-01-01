use std::{error::Error, time::Duration};

use tokio::time::timeout;

use security_hub_data_schema::{SecurityHubRequest, SecurityHubResponse};
use websocket::LocalServerConnection;

const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(300);
const SEND_TIMEOUT: Duration = Duration::from_secs(30);

/* One client: its failures end its own connection and nothing else. */
pub(crate) struct Session {
    connection: LocalServerConnection,
}

impl Session {
    pub(crate) fn new(connection: LocalServerConnection) -> Self {
        Self { connection }
    }

    pub(crate) async fn serve(mut self) {
        if let Err(error) = self.exchange().await {
            eprintln!("security-hub connection failed: {error}");
        }
    }

    async fn exchange(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        while let Some(payload) = timeout(INACTIVITY_TIMEOUT, self.connection.receive()).await?? {
            let request: SecurityHubRequest = match serde_json::from_slice(&payload) {
                Ok(request) => request,
                Err(error) => {
                    eprintln!("invalid security-hub request: {error}");
                    continue;
                }
            };

            let response = Self::handle(request);
            let encoded = serde_json::to_string(&response)?;

            timeout(SEND_TIMEOUT, self.connection.send_text(encoded)).await??;
        }

        Ok(())
    }

    fn handle(request: SecurityHubRequest) -> SecurityHubResponse {
        match request {
            SecurityHubRequest::Ping => SecurityHubResponse::Pong,
        }
    }
}
