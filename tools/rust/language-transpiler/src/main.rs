mod configuration;
mod ecosystem_ecmascript;
mod ecosystem_rust;
mod engine_router;
mod generated_directory;
mod generated_path;
mod language_mappings;
mod orchestrator;
mod project_configuration;
mod projection;
mod raw_cli_arguments;
mod router;
mod source_language;
mod structured_cli_arguments;
mod subcommand;
mod target_group;
mod target_language;
mod target_runtimes;
mod transpilation;
mod transpiler;

use std::error::Error;

use orchestrator::Orchestrator;

fn main() -> Result<(), Box<dyn Error>> {
    Orchestrator::run_orchestrator()
}
