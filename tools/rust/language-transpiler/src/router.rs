use std::{error::Error, path::PathBuf};

use crate::structured_cli_arguments::StructuredCliArguments;
use crate::subcommand::Subcommand;

pub(crate) struct Router;

impl Router {
    pub(crate) fn resolve(arguments: StructuredCliArguments) -> Result<Subcommand, Box<dyn Error>> {
        let mut arguments = arguments.into_arguments().into_iter();

        let action = arguments.next().ok_or_else(Self::usage)?;

        let mut config = PathBuf::from("language-transpiler.json");

        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some("--config" | "-c") => {
                    let value = arguments.next().ok_or("--config requires a file path")?;

                    config = PathBuf::from(value);
                }

                Some("--help" | "-h") => {
                    return Err(Self::usage().into());
                }

                _ => {
                    return Err(format!(
                        "unknown argument: {}\n\n{}",
                        argument.to_string_lossy(),
                        Self::usage(),
                    )
                    .into());
                }
            }
        }

        Subcommand::resolve(&action, config).ok_or_else(|| {
            format!(
                "unknown command: {}\n\n{}",
                action.to_string_lossy(),
                Self::usage(),
            )
            .into()
        })
    }

    fn usage() -> String {
        let commands = Subcommand::names()
            .iter()
            .map(|name| format!("language-transpiler {name} [--config <file>]"))
            .collect::<Vec<_>>()
            .join("\n  ");

        "\
Usage:
  __SUBCOMMAND_USAGE__

Default config:
  language-transpiler.json"
            .replace("__SUBCOMMAND_USAGE__", &commands)
    }
}
