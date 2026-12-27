use std::error::Error;

use crate::{typescript_runtime::TypeScriptRuntime, typescript_type::TypeScriptType};

pub(crate) struct RuntimeTypeTranspiler;

impl RuntimeTypeTranspiler {
    pub(crate) fn transpile(
        rust_path: &str,
        runtime: TypeScriptRuntime,
    ) -> Option<Result<TypeScriptType, Box<dyn Error>>> {
        if runtime == TypeScriptRuntime::Node
            && (rust_path.starts_with("tokio_tungstenite::")
                || rust_path.starts_with("tungstenite::"))
        {
            let name = match rust_path.rsplit("::").next().unwrap_or_default() {
                "WebSocketStream" => Some("NodeWebSocketStream"),
                "WebSocketConfig" => Some("NodeWebSocketConfig"),
                "Bytes" => Some("Bytes"),
                "Utf8Bytes" => Some("Utf8Bytes"),
                _ => None,
            };

            if let Some(name) = name {
                return Some(Ok(Self::node_runtime(name)));
            }
        }

        match rust_path {
            "std::error::Error"
            | "std::io::Error"
            | "tokio_tungstenite::tungstenite::Error"
            | "tungstenite::Error" => Some(Ok(TypeScriptType::raw("Error"))),

            "std::net::TcpListener" | "tokio::net::TcpListener" => Some(runtime.tcp_listener()),

            "std::net::TcpStream" | "tokio::net::TcpStream" => Some(runtime.tcp_stream()),

            _ => None,
        }
    }

    fn node_runtime(name: &str) -> TypeScriptType {
        TypeScriptType::external("./node_runtime", name, name)
    }
}
