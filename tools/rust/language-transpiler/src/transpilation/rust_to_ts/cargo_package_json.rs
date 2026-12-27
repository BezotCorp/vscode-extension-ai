use std::{collections::BTreeMap, error::Error, path::Path};

use serde_json::json;

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeScriptPackageJson},
    ecosystem_rust::CargoPackage,
};

/* The package.json that describes a Cargo package once transpiled. */
pub(crate) struct CargoPackageJson<'a> {
    package: &'a CargoPackage,
    name: Option<&'a str>,
    publish: bool,
    output: &'a Path,
    environment: Option<JsEnvironment>,
    dependencies: &'a BTreeMap<String, String>,
}

impl<'a> CargoPackageJson<'a> {
    pub(crate) fn new(
        package: &'a CargoPackage,
        name: Option<&'a str>,
        publish: bool,
        output: &'a Path,
        environment: Option<JsEnvironment>,
        dependencies: &'a BTreeMap<String, String>,
    ) -> Self {
        Self {
            package,
            name,
            publish,
            output,
            environment,
            dependencies,
        }
    }

    pub(crate) fn render(&self) -> Result<String, Box<dyn Error>> {
        let package = self.package;

        let name = self
            .name
            .map(str::to_owned)
            .unwrap_or_else(|| format!("@generated/{}", package.name()));

        let mut manifest = TypeScriptPackageJson::new(
            name,
            !self.publish,
            self.output,
            self.environment,
            self.dependencies,
        )?;

        if package.kind().has_library() {
            manifest.add_library();
        }

        if package.kind().has_binary() {
            if package.binaries().len() != 1 {
                return Err("multiple executable targets are not supported yet".into());
            }

            manifest.add_executable(&package.binaries()[0]);
        }

        manifest.set(
            "languageTranspiler",
            json!({
                "sourcePackage": package.name(),
                "cargoTargetKind": package.kind().as_str(),
                "cargoBinaries": package.binaries(),
                "runtime": self.environment.map_or("generic", JsEnvironment::as_str)
            }),
        );

        manifest.render()
    }
}
