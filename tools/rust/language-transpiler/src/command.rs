use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
};

use crate::transpiler::Transpiler;

pub(crate) enum Command {
    Generate(PathBuf),
    Check(PathBuf),
}

impl Command {
    pub(crate) fn parse() -> Result<Self, Box<dyn Error>> {
        let mut arguments = env::args().skip(1);

        let action = arguments.next().ok_or_else(Self::usage)?;

        let mut config = PathBuf::from("language-transpiler.json");

        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--config" | "-c" => {
                    let value = arguments.next().ok_or("--config requires a file path")?;

                    config = PathBuf::from(value);
                }

                "--help" | "-h" => {
                    return Err(Self::usage().into());
                }

                _ => {
                    return Err(
                        format!("unknown argument: {argument}\n\n{}", Self::usage(),).into(),
                    );
                }
            }
        }

        match action.as_str() {
            "generate" => Ok(Self::Generate(config)),
            "check" => Ok(Self::Check(config)),

            _ => Err(format!("unknown command: {action}\n\n{}", Self::usage(),).into()),
        }
    }

    pub(crate) fn config_path(&self) -> &Path {
        match self {
            Self::Generate(path) | Self::Check(path) => path,
        }
    }

    pub(crate) fn run(&self, transpiler: &Transpiler) -> Result<(), Box<dyn Error>> {
        match self {
            Self::Generate(_) => transpiler.generate(),

            Self::Check(_) => transpiler.check(),
        }
    }

    fn usage() -> String {
        "\
Usage:
  language-transpiler generate [--config <file>]
  language-transpiler check [--config <file>]

Default config:
  language-transpiler.json"
            .to_owned()
    }
}
