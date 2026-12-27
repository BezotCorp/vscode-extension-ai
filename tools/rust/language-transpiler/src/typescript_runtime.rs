use std::{error::Error, fs, path::Path};

use serde::Deserialize;
use serde_json::Value;

use crate::typescript_type::TypeScriptType;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TypeScriptRuntime {
    Node,
    Bun,
    Deno,
    Browser,
    Generic,
}

impl TypeScriptRuntime {
    pub(crate) fn detect(output: &Path) -> Self {
        let mut current = Some(output);

        while let Some(directory) = current {
            if directory.join("deno.json").is_file() || directory.join("deno.jsonc").is_file() {
                return Self::Deno;
            }

            if directory.join("bun.lock").is_file() || directory.join("bun.lockb").is_file() {
                return Self::Bun;
            }

            let package_json = directory.join("package.json");

            if package_json.is_file() {
                if let Ok(content) = fs::read_to_string(&package_json)
                    && let Ok(package) = serde_json::from_str::<Value>(&content)
                {
                    if package
                        .get("packageManager")
                        .and_then(Value::as_str)
                        .map(|value| value.starts_with("bun@"))
                        .unwrap_or(false)
                    {
                        return Self::Bun;
                    }

                    if package.get("browser").is_some() && !Self::looks_like_node(&package) {
                        return Self::Browser;
                    }
                }

                return Self::Node;
            }

            current = directory.parent();
        }

        Self::Generic
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Bun => "bun",
            Self::Deno => "deno",
            Self::Browser => "browser",
            Self::Generic => "generic",
        }
    }

    pub(crate) fn type_dependency(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Node => Some(("@types/node", "*")),
            Self::Bun => Some(("@types/bun", "*")),
            Self::Deno | Self::Browser | Self::Generic => None,
        }
    }

    pub(crate) fn compiler_types(self) -> &'static [&'static str] {
        match self {
            Self::Node | Self::Bun => &["node"],
            Self::Deno | Self::Browser | Self::Generic => &[],
        }
    }

    pub(crate) fn tcp_listener(self) -> Result<TypeScriptType, Box<dyn Error>> {
        match self {
            Self::Node => Ok(TypeScriptType::external(
                "./node_runtime",
                "NodeTcpListener",
                "NodeTcpListener",
            )),

            Self::Bun => Ok(TypeScriptType::external(
                "node:net",
                "Server as BunTcpListener",
                "BunTcpListener",
            )),

            Self::Deno => Ok(TypeScriptType::raw("Deno.TcpListener")),

            Self::Browser => Err("TcpListener has no native browser equivalent".into()),

            Self::Generic => {
                Err("cannot map TcpListener without a detected TypeScript runtime".into())
            }
        }
    }

    pub(crate) fn tcp_stream(self) -> Result<TypeScriptType, Box<dyn Error>> {
        match self {
            Self::Node => Ok(TypeScriptType::external(
                "node:net",
                "Socket as NodeTcpStream",
                "NodeTcpStream",
            )),

            Self::Bun => Ok(TypeScriptType::external(
                "node:net",
                "Socket as BunTcpStream",
                "BunTcpStream",
            )),

            Self::Deno => Ok(TypeScriptType::raw("Deno.TcpConn")),

            Self::Browser => Err("TcpStream has no native browser equivalent".into()),

            Self::Generic => {
                Err("cannot map TcpStream without a detected TypeScript runtime".into())
            }
        }
    }

    fn looks_like_node(package: &Value) -> bool {
        if package
            .pointer("/engines/node")
            .and_then(Value::as_str)
            .is_some()
        {
            return true;
        }

        if package
            .pointer("/engines/vscode")
            .and_then(Value::as_str)
            .is_some()
        {
            return true;
        }

        for section in ["dependencies", "devDependencies", "peerDependencies"] {
            if package
                .get(section)
                .and_then(Value::as_object)
                .map(|dependencies| dependencies.contains_key("@types/node"))
                .unwrap_or(false)
            {
                return true;
            }
        }

        false
    }
}
