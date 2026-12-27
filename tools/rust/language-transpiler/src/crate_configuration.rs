use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::ecosystem_ecmascript::{JsEnvironment, JsEnvironmentDetector};

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CrateConfiguration {
    source: PathBuf,
    output: PathBuf,
    #[serde(default, rename = "runtime")]
    environment: Option<ConfiguredEnvironment>,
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
     * Explicit environment from the configuration, otherwise detected
     * from the project files above the output directory.
     */
    pub(crate) fn environment(&self) -> Option<JsEnvironment> {
        match self.environment {
            Some(configured) => configured.environment(),
            None => JsEnvironmentDetector::new(&self.output).detect(),
        }
    }
}

/* What "runtime" may say in the configuration file. */
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ConfiguredEnvironment {
    Node,
    Bun,
    Deno,
    Browser,
    Generic,
}

impl ConfiguredEnvironment {
    fn environment(self) -> Option<JsEnvironment> {
        match self {
            Self::Node => Some(JsEnvironment::Node),
            Self::Bun => Some(JsEnvironment::Bun),
            Self::Deno => Some(JsEnvironment::Deno),
            Self::Browser => Some(JsEnvironment::Browser),
            Self::Generic => None,
        }
    }
}
