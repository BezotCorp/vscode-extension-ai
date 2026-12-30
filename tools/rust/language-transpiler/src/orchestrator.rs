use std::error::Error;

use crate::configuration::Configuration;
use crate::engine_router::EngineRouter;
use crate::raw_cli_arguments::RawCliArguments;
use crate::router::Router;
use crate::transpiler::Transpiler;

pub(crate) struct Orchestrator;

impl Orchestrator {
    pub(crate) fn run_orchestrator() -> Result<(), Box<dyn Error>> {
        let raw_arguments = RawCliArguments::collect();
        let structured_arguments = raw_arguments.structure();
        let subcommand = Router::resolve(structured_arguments)?;

        let config_path = subcommand.config_path();
        let configuration = Configuration::load(config_path)?;

        let directory = config_path
            .parent()
            .filter(|directory| !directory.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));

        let engines = EngineRouter::resolve(configuration, directory)?;

        let transpiler = Transpiler::new(engines);

        subcommand.execute(&transpiler)
    }
}
