use std::{collections::BTreeMap, error::Error};

use serde_json::json;

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeScriptPackageJson},
    ecosystem_rust::CargoPackage,
};

/* Maps Cargo package metadata into an ECMAScript package manifest. */
pub(crate) struct CargoPackageJson<'a> {
    package: &'a CargoPackage,
    environment: Option<JsEnvironment>,
    dependencies: &'a BTreeMap<String, String>,
}

impl<'a> CargoPackageJson<'a> {
    pub(crate) fn new(
        package: &'a CargoPackage,
        environment: Option<JsEnvironment>,
        dependencies: &'a BTreeMap<String, String>,
    ) -> Self {
        Self {
            package,
            environment,
            dependencies,
        }
    }

    pub(crate) fn package_name(package: &CargoPackage) -> String {
        package
            .published_name()
            .map_or_else(|| package.name().to_ascii_lowercase(), str::to_owned)
    }

    pub(crate) fn is_private(package: &CargoPackage) -> bool {
        package.publish_registries().is_some()
    }

    pub(crate) fn render_distribution(
        &self,
        environments: &[Option<JsEnvironment>],
    ) -> Result<String, Box<dyn Error>> {
        let package = self.package;

        if !package.kind().has_library() || package.kind().has_binary() {
            return Err("multiple runtime distribution currently requires a library".into());
        }

        let mut manifest = TypeScriptPackageJson::new(
            Self::package_name(package),
            package.version().to_owned(),
            Self::is_private(package),
            None,
            self.dependencies,
        )?;

        manifest.add_distribution(environments);

        manifest.set(
            "languageTranspiler",
            json!({
                "sourcePackage": package.name(),
                "cargoTargetKind": package.kind().as_str(),
                "cargoBinaries": package.binaries(),
                "runtimes": environments
                    .iter()
                    .map(|environment| {
                        environment.map_or("generic", JsEnvironment::as_str)
                    })
                    .collect::<Vec<_>>()
            }),
        );

        manifest.render()
    }

    pub(crate) fn render(&self) -> Result<String, Box<dyn Error>> {
        let package = self.package;

        let mut manifest = TypeScriptPackageJson::new(
            Self::package_name(package),
            package.version().to_owned(),
            Self::is_private(package),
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
