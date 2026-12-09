use std::{fs, path::Path};

use serde::Deserialize;
use serde_json::Value;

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
