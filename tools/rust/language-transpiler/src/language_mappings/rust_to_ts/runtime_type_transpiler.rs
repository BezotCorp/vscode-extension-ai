use std::error::Error;

use crate::{
    ecosystem_ecmascript::{JsEnvironment, NodeWebSocketTypes, TcpTypes, TypeScriptType},
    language_mappings::RustTypeTranspiledIntoTs,
};

pub(crate) struct RuntimeTypeTranspiler {
    environment: Option<JsEnvironment>,
}

impl RuntimeTypeTranspiler {
    pub(crate) fn new(environment: Option<JsEnvironment>) -> Self {
        Self { environment }
    }

    pub(crate) fn transpile(
        &self,
        rust_path: &str,
    ) -> Option<Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>>> {
        if rust_path.starts_with("tokio_tungstenite::") || rust_path.starts_with("tungstenite::") {
            let name = rust_path.rsplit("::").next().unwrap_or_default();

            let mapped_name = match name {
                "WebSocketStream" => Some("NodeWebSocketStream"),
                "WebSocketConfig" => Some("NodeWebSocketConfig"),
                "Bytes" => Some("Bytes"),
                "Utf8Bytes" => Some("Utf8Bytes"),
                _ => None,
            };

            if let Some(websocket_type) = mapped_name.and_then(|name| {
                NodeWebSocketTypes::for_environment(self.environment)
                    .and_then(|types| types.type_named(name))
            }) {
                return Some(Ok(websocket_type));
            }
        }

        match rust_path {
            "std::error::Error"
            | "std::io::Error"
            | "tokio_tungstenite::tungstenite::Error"
            | "tungstenite::Error" => Some(Ok(TypeScriptType::raw("globalThis.Error"))),

            "std::net::TcpListener" | "tokio::net::TcpListener" => {
                if self.environment == Some(JsEnvironment::Node) {
                    Some(Ok(TypeScriptType::external(
                        "./node_runtime",
                        "NodeTcpListener",
                        "NodeTcpListener",
                    )))
                } else {
                    Some(TcpTypes::for_environment(self.environment).listener())
                }
            }

            "std::net::TcpStream" | "tokio::net::TcpStream" => {
                Some(TcpTypes::for_environment(self.environment).stream())
            }

            _ => None,
        }
    }
}
