use std::{error::Error, fs, path::Path};

use serde::Deserialize;

use crate::{target_group::TargetGroup, transpilation::CrateConfiguration};

#[derive(Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum Configuration {
    Groups { groups: Vec<TargetGroup> },
    Legacy { crates: Vec<CrateConfiguration> },
}

impl Configuration {
    pub(crate) fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        let content = fs::read_to_string(path).map_err(|error| {
            format!(
                "cannot read language-transpiler config {}: {error}",
                path.display()
            )
        })?;

        serde_json::from_str(&content).map_err(|error| {
            format!(
                "cannot parse language-transpiler config {}: {error}",
                path.display(),
            )
            .into()
        })
    }
}
