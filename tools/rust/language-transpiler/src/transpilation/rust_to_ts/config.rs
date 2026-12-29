use std::{error::Error, path::Path};

use crate::{generated_path::GeneratedPath, transpilation::CrateConfiguration};

#[derive(Debug)]
pub(crate) struct Config {
    crates: Vec<CrateConfiguration>,
}

impl Config {
    pub(crate) fn new(
        crates: Vec<CrateConfiguration>,
        directory: &Path,
    ) -> Result<Self, Box<dyn Error>> {
        if crates.is_empty() {
            return Err("language-transpiler config contains no projects".into());
        }

        let mut config = Self { crates };

        for crate_configuration in &mut config.crates {
            crate_configuration.resolve_from(directory);
        }

        config.validate_paths()?;

        Ok(config)
    }

    fn validate_paths(&self) -> Result<(), Box<dyn Error>> {
        let mut sources = Vec::new();
        let mut outputs = Vec::new();

        for configuration in &self.crates {
            let source = configuration.source().canonicalize()?;

            configuration.output().validate_directory_ancestors()?;

            let output = configuration.output().normalized()?;

            if sources.contains(&source) {
                return Err(
                    format!("duplicate configured Rust source: {}", source.display(),).into(),
                );
            }

            sources.push(source);
            outputs.push(output);
        }

        for (index, output) in outputs.iter().enumerate() {
            let portable = output.manifest_entry().to_lowercase();

            for other in &outputs[..index] {
                let other = other.manifest_entry().to_lowercase();

                if portable == other
                    || portable.starts_with(&format!("{other}/"))
                    || other.starts_with(&format!("{portable}/"))
                {
                    return Err(format!(
                        "overlapping generated output directories: {portable} and {other}",
                    )
                    .into());
                }
            }

            for source in &sources {
                let source = source.manifest_entry().to_lowercase();

                if portable == source
                    || portable == format!("{source}/src")
                    || portable.starts_with(&format!("{source}/src/"))
                    || source.starts_with(&format!("{portable}/"))
                {
                    return Err(format!(
                        "generated output overlaps Rust source: {portable} and {source}",
                    )
                    .into());
                }
            }
        }

        Ok(())
    }

    pub(crate) fn crates(&self) -> &[CrateConfiguration] {
        &self.crates
    }

    /* The configured crate whose sources are in this canonical directory. */
    pub(crate) fn crate_at(&self, source: &Path) -> Option<&CrateConfiguration> {
        self.crates.iter().find(|candidate| {
            candidate
                .source()
                .canonicalize()
                .is_ok_and(|candidate| candidate == source)
        })
    }
}
