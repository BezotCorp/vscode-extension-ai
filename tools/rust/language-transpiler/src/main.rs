mod behavior_emission;
mod cargo_package;
mod cargo_package_kind;
mod command;
mod config;
mod crate_configuration;
mod crate_parser;
mod generated_directory;
mod language_mappings;
mod projection;
mod reachable_item;
mod runtime_type_transpiler;
mod rust_declaration;
mod rust_expression_types;
mod rust_program;
mod rust_reachability;
mod rust_source_context;
mod rust_target_info;
mod rust_type_transpiled_into_ts;
mod serde_attributes;
mod transpiled_package;
mod transpiler;
mod type_transpiler;
mod typescript_behavior_emitter;
mod typescript_emitter;
mod typescript_expression_emitter;
mod typescript_file;
mod typescript_identifiers;
mod typescript_node_runtime;
mod typescript_package;
mod typescript_runtime;
mod typescript_rust_runtime;
mod typescript_type;
mod typescript_validator;

use std::error::Error;

use command::Command;
use config::Config;
use transpiler::Transpiler;

fn main() -> Result<(), Box<dyn Error>> {
    let command = Command::parse()?;

    let config = Config::load(command.config_path())?;

    let transpiler = Transpiler::new(config)?;

    match command {
        Command::Generate(_) => transpiler.generate(),

        Command::Check(_) => transpiler.check(),
    }
}
