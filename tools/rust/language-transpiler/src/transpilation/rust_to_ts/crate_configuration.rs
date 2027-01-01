use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{
    ecosystem_ecmascript::{JsEnvironment, JsEnvironmentDetector},
    transpilation::ConfiguredEnvironment,
};

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CrateConfiguration {
    source: PathBuf,
    output: PathBuf,
    package: Option<String>,
    publish: Option<bool>,
    #[serde(default, rename = "runtime")]
    environment: Option<ConfiguredEnvironment>,
    #[serde(skip)]
    runtimes: Vec<ConfiguredEnvironment>,
}

impl CrateConfiguration {
    pub(crate) fn new(
        source: PathBuf,
        output: PathBuf,
        runtimes: Vec<ConfiguredEnvironment>,
    ) -> Self {
        Self {
            source,
            output,
            package: None,
            publish: None,
            environment: runtimes.first().copied(),
            runtimes,
        }
    }

    pub(crate) fn environments(&self) -> Vec<Option<JsEnvironment>> {
        if self.runtimes.is_empty() {
            return vec![self.environment()];
        }

        self.runtimes
            .iter()
            .map(|runtime| runtime.environment())
            .collect()
    }

    pub(crate) fn for_environment(&self, environment: Option<JsEnvironment>) -> Self {
        let mut configuration = self.clone();

        configuration.runtimes.clear();
        configuration.environment = Some(match environment {
            Some(JsEnvironment::Node) => ConfiguredEnvironment::Node,
            Some(JsEnvironment::Bun) => ConfiguredEnvironment::Bun,
            Some(JsEnvironment::Deno) => ConfiguredEnvironment::Deno,
            Some(JsEnvironment::Browser) => ConfiguredEnvironment::Browser,
            None => ConfiguredEnvironment::Generic,
        });

        configuration
    }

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

    pub(crate) fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    pub(crate) fn publish(&self) -> Option<bool> {
        self.publish
    }

    pub(crate) fn output(&self) -> &Path {
        &self.output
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
