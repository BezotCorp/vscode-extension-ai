use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::typescript_runtime::TypeScriptRuntime;

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CrateConfiguration {
    source: PathBuf,
    output: PathBuf,
    #[serde(default)]
    runtime: Option<TypeScriptRuntime>,
    #[serde(default)]
    publish: bool,
    #[serde(default, rename = "package")]
    package_name: Option<String>,
}

impl CrateConfiguration {
    pub(crate) fn resolve_from(&mut self, directory: &Path) {
        if self.source.is_relative() {
            self.source = directory.join(&self.source);
        }

        if self.output.is_relative() {
            self.output = directory.join(&self.output);
        }
    }

    pub(crate) fn source(&self) -> &Path {
        &self.source
    }

    pub(crate) fn output(&self) -> &Path {
        &self.output
    }

    pub(crate) fn publish(&self) -> bool {
        self.publish
    }

    pub(crate) fn package_name(&self) -> Option<&str> {
        self.package_name.as_deref()
    }

    /*
     * Explicit runtime from the configuration, otherwise detected
     * from the nearest package.json above the output directory.
     */
    pub(crate) fn runtime(&self) -> TypeScriptRuntime {
        self.runtime
            .unwrap_or_else(|| TypeScriptRuntime::detect(&self.output))
    }
}
