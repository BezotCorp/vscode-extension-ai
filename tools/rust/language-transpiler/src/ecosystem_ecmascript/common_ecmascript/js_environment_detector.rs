use std::path::Path;

use crate::ecosystem_ecmascript::{JsEnvironment, PackageManifest};

/* Guesses the environment from the project files above a directory. */
pub(crate) struct JsEnvironmentDetector<'a> {
    directory: &'a Path,
}

impl<'a> JsEnvironmentDetector<'a> {
    pub(crate) fn new(directory: &'a Path) -> Self {
        Self { directory }
    }

    pub(crate) fn detect(&self) -> Option<JsEnvironment> {
        for directory in self.directory.ancestors() {
            if directory.join("deno.json").is_file() || directory.join("deno.jsonc").is_file() {
                return Some(JsEnvironment::Deno);
            }

            if directory.join("bun.lock").is_file() || directory.join("bun.lockb").is_file() {
                return Some(JsEnvironment::Bun);
            }

            let package_json = directory.join("package.json");

            if package_json.is_file() {
                let environment = match PackageManifest::read(&package_json) {
                    Some(manifest) if manifest.uses_bun() => JsEnvironment::Bun,
                    Some(manifest) if manifest.targets_browser() => JsEnvironment::Browser,
                    _ => JsEnvironment::Node,
                };

                return Some(environment);
            }
        }

        None
    }
}
