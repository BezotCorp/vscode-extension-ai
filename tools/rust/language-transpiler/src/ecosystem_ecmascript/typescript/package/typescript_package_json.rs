use std::{collections::BTreeMap, error::Error, path::Path};

use serde_json::{Value, json};

use crate::ecosystem_ecmascript::{JsEnvironment, PackageJson, TypeDeclarationsPackage};

/* What makes a package.json a TypeScript one. */
pub(crate) struct TypeScriptPackageJson {
    manifest: PackageJson,
}

impl TypeScriptPackageJson {
    pub(crate) fn new(
        name: String,
        private: bool,
        output: &Path,
        environment: Option<JsEnvironment>,
        dependencies: &BTreeMap<String, String>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut manifest = PackageJson::new(name, private, output)?;

        manifest.set(
            "scripts",
            json!({
                "build": if dependencies.is_empty() {
                    "tsc -p ."
                } else {
                    "tsc --build"
                },
                "check": "tsc -p . --noEmit"
            }),
        );

        manifest.set("devDependencies", json!({ "typescript": "^7.0.2" }));

        if let Some(declarations) = TypeDeclarationsPackage::for_environment(environment) {
            manifest.add_dependency(declarations.name(), declarations.version().to_owned());
        }

        for (name, dependency) in dependencies {
            manifest.add_dependency(name, format!("link:{dependency}"));
        }

        Ok(Self { manifest })
    }

    pub(crate) fn add_library(&mut self) {
        self.manifest.set_library_entry("./dist/index.js");
        self.manifest
            .add_export_condition("types", "./dist/index.d.ts");
        self.manifest.set("types", json!("./dist/index.d.ts"));
        self.manifest.set("files", json!(["dist"]));
    }

    pub(crate) fn add_executable(&mut self, name: &str) {
        self.manifest.set_executable(name, "./dist/main.js");
        self.manifest.set("files", json!(["dist"]));
    }

    pub(crate) fn set(&mut self, key: &str, value: Value) {
        self.manifest.set(key, value);
    }

    pub(crate) fn render(self) -> Result<String, Box<dyn Error>> {
        self.manifest.render()
    }
}
