use std::{error::Error, path::Path};

use crate::{
    configuration::Configuration,
    source_language::SourceLanguage,
    target_language::TargetLanguage,
    transpilation::{Config, CrateConfiguration, RustToTsEngine, TranspilationEngine},
};

pub(crate) struct EngineRouter;

impl EngineRouter {
    pub(crate) fn resolve(
        configuration: Configuration,
        directory: &Path,
    ) -> Result<Vec<Box<dyn TranspilationEngine>>, Box<dyn Error>> {
        let mut crates = Vec::new();

        match configuration {
            Configuration::Legacy { crates: configured } => {
                crates.extend(configured);
            }

            Configuration::Groups { groups } => {
                for group in groups {
                    let (target, runtimes, projects) = group.into_parts()?;
                    let runtimes = runtimes.into_runtimes();

                    if projects.is_empty() {
                        return Err("target group contains no projects".into());
                    }

                    for project in projects {
                        let source = directory.join(project.source());
                        let language = SourceLanguage::detect(&source)?;

                        match (language, target) {
                            (SourceLanguage::Rust, TargetLanguage::TypeScript) => {
                                let (source, output) = project.into_paths();

                                crates.push(CrateConfiguration::new(
                                    source,
                                    output,
                                    runtimes.clone(),
                                ));
                            }
                        }
                    }
                }
            }
        }

        let config = Config::new(crates, directory)?;
        let engine = RustToTsEngine::new(config)?;

        Ok(vec![Box::new(engine)])
    }
}
