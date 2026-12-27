use std::{fs, path::Path};

use serde_json::Value;

/* An existing package.json, read to learn what the project targets. */
pub(crate) struct PackageManifest {
    content: Value,
}

impl PackageManifest {
    pub(crate) fn read(path: &Path) -> Option<Self> {
        let content = fs::read_to_string(path).ok()?;
        let content = serde_json::from_str(&content).ok()?;

        Some(Self { content })
    }

    pub(crate) fn uses_bun(&self) -> bool {
        self.content
            .get("packageManager")
            .and_then(Value::as_str)
            .is_some_and(|value| value.starts_with("bun@"))
    }

    pub(crate) fn targets_browser(&self) -> bool {
        self.content.get("browser").is_some() && !self.looks_like_node()
    }

    fn looks_like_node(&self) -> bool {
        let declares_engine = ["/engines/node", "/engines/vscode"].iter().any(|engine| {
            self.content
                .pointer(engine)
                .and_then(Value::as_str)
                .is_some()
        });

        declares_engine
            || ["dependencies", "devDependencies", "peerDependencies"]
                .iter()
                .any(|section| {
                    self.content
                        .get(section)
                        .and_then(Value::as_object)
                        .is_some_and(|dependencies| dependencies.contains_key("@types/node"))
                })
    }
}
