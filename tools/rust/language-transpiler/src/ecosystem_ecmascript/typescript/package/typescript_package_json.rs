use std::{collections::BTreeMap, error::Error};

use serde_json::{Value, json};

use crate::ecosystem_ecmascript::{JsEnvironment, PackageJson, TypeDeclarationsPackage};

/* What makes a package.json a TypeScript one. */
pub(crate) struct TypeScriptPackageJson {
    manifest: PackageJson,
}

impl TypeScriptPackageJson {
    pub(crate) fn new(
        name: String,
        version: String,
        private: bool,
        environment: Option<JsEnvironment>,
        dependencies: &BTreeMap<String, String>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut manifest = PackageJson::new(name, version, private);

        manifest.set("type", json!("module"));

        manifest.set(
            "scripts",
            json!({
                "build": "tsc -p .",
                "check": "tsc -p . --noEmit"
            }),
        );

        manifest.set("devDependencies", json!({ "typescript": "^7.0.2" }));

        if let Some(declarations) = TypeDeclarationsPackage::for_environment(environment) {
            manifest.add_dependency(declarations.name(), declarations.version().to_owned());
        }

        if environment == Some(JsEnvironment::Bun) {
            manifest.add_dependency(
                TypeDeclarationsPackage::Node.name(),
                TypeDeclarationsPackage::Node.version().to_owned(),
            );
        }

        for (name, dependency) in dependencies {
            manifest.add_dependency(name, dependency.clone());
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

    pub(crate) fn add_distribution(&mut self, environments: &[Option<JsEnvironment>]) {
        self.manifest.set(
            "scripts",
            json!({
                "build": "tsc --build",
                "check": "tsc --build"
            }),
        );

        self.manifest.set("files", json!(["dist"]));

        // Explicit runtime conditions precede the default fallback.
        for environment in [
            Some(JsEnvironment::Deno),
            Some(JsEnvironment::Bun),
            Some(JsEnvironment::Browser),
            None,
            Some(JsEnvironment::Node),
        ] {
            if !environments.contains(&environment) {
                continue;
            }

            let variant = environment.map_or("generic", JsEnvironment::as_str);

            let condition = environment.map_or("generic", JsEnvironment::as_str);

            self.manifest.add_runtime_export(
                condition,
                format!("./dist/{variant}/index.d.ts"),
                format!("./dist/{variant}/index.js"),
            );

            if let Some(declarations) = TypeDeclarationsPackage::for_environment(environment) {
                self.manifest
                    .add_dependency(declarations.name(), declarations.version().to_owned());
            }
        }

        if environments.contains(&Some(JsEnvironment::Bun)) {
            self.manifest.add_dependency(
                TypeDeclarationsPackage::Node.name(),
                TypeDeclarationsPackage::Node.version().to_owned(),
            );
        }

        if environments.contains(&None) {
            self.manifest.add_runtime_export(
                "default",
                "./dist/generic/index.d.ts".to_owned(),
                "./dist/generic/index.js".to_owned(),
            );
        }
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
