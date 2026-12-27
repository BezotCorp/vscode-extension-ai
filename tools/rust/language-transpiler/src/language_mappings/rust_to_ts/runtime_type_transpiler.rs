use std::error::Error;

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeScriptType},
    language_mappings::{MappedType, NodeWebSocketTypes, TcpTypes},
};

pub(crate) struct RuntimeTypeTranspiler {
    environment: Option<JsEnvironment>,
}

impl RuntimeTypeTranspiler {
    pub(crate) fn new(environment: Option<JsEnvironment>) -> Self {
        Self { environment }
    }

    pub(crate) fn transpile(&self, rust_path: &str) -> Option<Result<MappedType, Box<dyn Error>>> {
        if rust_path.starts_with("tokio_tungstenite::") || rust_path.starts_with("tungstenite::") {
            let name = rust_path.rsplit("::").next().unwrap_or_default();

            if let Some(websocket_type) = NodeWebSocketTypes::for_environment(self.environment)
                .and_then(|types| types.type_named(name))
            {
                return Some(Ok(websocket_type));
            }
        }

        match rust_path {
            "std::error::Error"
            | "std::io::Error"
            | "tokio_tungstenite::tungstenite::Error"
            | "tungstenite::Error" => Some(Ok(TypeScriptType::raw("Error"))),

            "std::net::TcpListener" | "tokio::net::TcpListener" => {
                Some(TcpTypes::for_environment(self.environment).listener())
            }

            "std::net::TcpStream" | "tokio::net::TcpStream" => {
                Some(TcpTypes::for_environment(self.environment).stream())
            }

            _ => None,
        }
    }
}
