use std::env;

use crate::command::Command;
use crate::{Result, invalid};

#[derive(Debug)]
pub(crate) struct Cli {
    command: Command,
    repository: String,
    revision: String,
}

impl Cli {
    pub(crate) fn parse() -> Result<Self> {
        let mut arguments = env::args().skip(1);

        let command = match arguments.next().as_deref() {
            Some("analyze") => Command::Analyze,
            Some("prepare") => Command::Prepare,
            Some(argument) => {
                return Err(invalid(format!("Unknown command: {argument}",)).into());
            }
            None => {
                return Err(invalid("Missing command: analyze or prepare").into());
            }
        };

        let mut repository = None;
        let mut revision = None;

        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--repository" | "-r" => {
                    repository = Some(
                        arguments
                            .next()
                            .ok_or_else(|| invalid("Missing value after --repository"))?,
                    );
                }

                "--revision" | "--ref" => {
                    revision = Some(
                        arguments
                            .next()
                            .ok_or_else(|| invalid("Missing value after --revision"))?,
                    );
                }

                "--help" | "-h" => {
                    print_help();
                    std::process::exit(0);
                }

                argument => {
                    return Err(invalid(format!("Unknown argument: {argument}",)).into());
                }
            }
        }

        Ok(Self {
            command,
            repository: repository.ok_or_else(|| invalid("Missing --repository <source>"))?,
            revision: revision.ok_or_else(|| invalid("Missing --revision <revision>"))?,
        })
    }

    pub(crate) fn command(&self) -> Command {
        self.command
    }

    pub(crate) fn repository(&self) -> &str {
        &self.repository
    }

    pub(crate) fn revision(&self) -> &str {
        &self.revision
    }
}

fn print_help() {
    println!(
        "\
Usage:
  release-manager <command> --repository <source> --revision <revision>

Commands:
  analyze
  prepare

Arguments:
  -r, --repository <source>
      Git repository source.
      May be a local repository path or a remote Git URL.

  --revision, --ref <revision>
      Git revision to use as the source state.
      May be a branch, ref, tag or commit SHA.

Examples:
  release-manager analyze \
    --repository . \
    --revision HEAD

  release-manager analyze \
    --repository git@github.com:owner/project.git \
    --revision refs/heads/main

  release-manager analyze \
    --repository https://github.com/owner/project.git \
    --revision refs/heads/main
"
    );
}
