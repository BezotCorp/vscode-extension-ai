mod command;
mod ecosystem_ecmascript;
mod ecosystem_rust;
mod generated_directory;
mod generated_path;
mod language_mappings;
mod projection;
mod transpilation;
mod transpiler;

use std::error::Error;

use command::Command;
use transpilation::{Config, RustToTsEngine};
use transpiler::Transpiler;

fn main() -> Result<(), Box<dyn Error>> {
    let command = Command::parse()?;

    let config = Config::load(command.config_path())?;

    let engine = Box::new(RustToTsEngine::new(config)?);
    let transpiler = Transpiler::new(vec![engine]);

    command.run(&transpiler)
}
