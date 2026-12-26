use security_hub_data_schema::{SecurityHubRequest, SecurityHubResponse};
use websocket::{LocalServer, TransportLimits};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = LocalServer::bind(TransportLimits::default()).await?;

    println!("{}", server.address()?);

    loop {
        let mut connection = server.accept().await?;

        while let Some(payload) = connection.receive().await? {
            let request: SecurityHubRequest = match serde_json::from_slice(&payload) {
                Ok(request) => request,
                Err(error) => {
                    eprintln!("invalid security-hub request: {error}");
                    continue;
                }
            };

            let response = handle(request);
            let encoded = serde_json::to_string(&response)?;

            connection.send_text(encoded).await?;
        }
    }
}

fn handle(request: SecurityHubRequest) -> SecurityHubResponse {
    match request {
        SecurityHubRequest::Ping => SecurityHubResponse::Pong,
    }
}
