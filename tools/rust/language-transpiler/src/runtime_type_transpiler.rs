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

            "std::net::TcpListener" | "tokio::net::TcpListener" => {
                Some(Self::tcp_listener(runtime))
            }

            "std::net::TcpStream" | "tokio::net::TcpStream" => Some(Self::tcp_stream(runtime)),

            _ => None,
        }
    }

    fn node_runtime(name: &str) -> TypeScriptType {
        TypeScriptType::external("./node_runtime", name, name)
    }

    fn tcp_listener(runtime: TypeScriptRuntime) -> Result<TypeScriptType, Box<dyn Error>> {
        match runtime {
            TypeScriptRuntime::Node => Ok(TypeScriptType::external(
                "./node_runtime",
                "NodeTcpListener",
                "NodeTcpListener",
            )),

            TypeScriptRuntime::Bun => Ok(TypeScriptType::external(
                "node:net",
                "Server as BunTcpListener",
                "BunTcpListener",
            )),

            TypeScriptRuntime::Deno => Ok(TypeScriptType::raw("Deno.TcpListener")),

            TypeScriptRuntime::Browser => {
                Err("TcpListener has no native browser equivalent".into())
            }

            TypeScriptRuntime::Generic => {
                Err("cannot map TcpListener without a detected TypeScript runtime".into())
            }
        }
    }

    fn tcp_stream(runtime: TypeScriptRuntime) -> Result<TypeScriptType, Box<dyn Error>> {
        match runtime {
            TypeScriptRuntime::Node => Ok(TypeScriptType::external(
                "node:net",
                "Socket as NodeTcpStream",
                "NodeTcpStream",
            )),

            TypeScriptRuntime::Bun => Ok(TypeScriptType::external(
                "node:net",
                "Socket as BunTcpStream",
                "BunTcpStream",
            )),

            TypeScriptRuntime::Deno => Ok(TypeScriptType::raw("Deno.TcpConn")),

            TypeScriptRuntime::Browser => Err("TcpStream has no native browser equivalent".into()),

            TypeScriptRuntime::Generic => {
                Err("cannot map TcpStream without a detected TypeScript runtime".into())
            }
        }
    }
}
