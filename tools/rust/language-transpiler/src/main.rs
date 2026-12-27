mod command;
mod config;
mod crate_configuration;
mod ecosystem_ecmascript;
mod ecosystem_rust;
mod generated_directory;
mod generated_path;
mod language_mappings;
mod linked_dependencies;
mod projection;
mod transpiled_package;
mod transpiler;

use std::error::Error;

use command::Command;
use config::Config;
use transpiler::Transpiler;

fn main() -> Result<(), Box<dyn Error>> {
    let command = Command::parse()?;

    let config = Config::load(command.config_path())?;

    let transpiler = Transpiler::new(config)?;

    command.run(&transpiler)
}
