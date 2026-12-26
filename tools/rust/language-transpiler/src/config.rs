use std::{error::Error, fs, path::Path};

use serde::Deserialize;

use crate::crate_configuration::CrateConfiguration;

#[derive(Debug, Deserialize)]
pub(crate) struct Config {
    crates: Vec<CrateConfiguration>,
}

impl Config {
    pub(crate) fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        let content = fs::read_to_string(path).map_err(|error| {
            format!(
                "cannot read language-transpiler config {}: {error}",
                path.display()
            )
        })?;

        let mut config: Self = serde_json::from_str(&content).map_err(|error| {
            format!(
                "cannot parse language-transpiler config {}: {error}",
                path.display()
            )
        })?;

        if config.crates.is_empty() {
            return Err("language-transpiler config contains no crates".into());
        }

        let directory = path.parent().unwrap_or_else(|| Path::new("."));

        for crate_configuration in &mut config.crates {
            crate_configuration.resolve_from(directory);
        }

        Ok(config)
    }

    pub(crate) fn crates(&self) -> &[CrateConfiguration] {
        &self.crates
    }
}
