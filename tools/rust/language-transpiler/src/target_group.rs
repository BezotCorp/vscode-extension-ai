use std::error::Error;

use serde::Deserialize;

use crate::target_runtimes::TargetRuntimes;

use crate::{
    project_configuration::ProjectConfiguration, target_language::TargetLanguage,
    transpilation::ConfiguredEnvironment,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TargetGroup {
    target: TargetLanguage,
    runtime: Option<ConfiguredEnvironment>,
    runtimes: Option<Vec<ConfiguredEnvironment>>,
    projects: Vec<ProjectConfiguration>,
}

impl TargetGroup {
    pub(crate) fn into_parts(
        self,
    ) -> Result<(TargetLanguage, TargetRuntimes, Vec<ProjectConfiguration>), Box<dyn Error>> {
        let runtimes = TargetRuntimes::resolve(self.runtime, self.runtimes)?;

        Ok((self.target, runtimes, self.projects))
    }
}
