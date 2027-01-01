use std::{env, process};

use crate::analyzer::ReleaseAnalyzer;
use crate::cli_action::CliAction;
use crate::failure_mode::FailureMode;
use crate::git_repository::GitRepository;
use crate::local_git_repository::LocalGitRepository;
use crate::preparer::ReleasePreparer;
use crate::{Result, invalid};

#[derive(Debug)]
pub(crate) struct Cli {
    action: CliAction,
    repository: String,
    revision: String,
    base_repository: Option<String>,
    base_revision: Option<String>,
    failure_mode: FailureMode,
}

impl Cli {
    pub(crate) fn parse() -> Result<Self> {
        let mut arguments = env::args().skip(1);

        let action = match arguments.next().as_deref() {
            Some("analyze") => CliAction::Analyze,
            Some("prepare") => CliAction::Prepare,

            Some("--help" | "-h") => {
                print_help();
                process::exit(0);
            }

            Some(argument) => {
                return Err(invalid(format!("Unknown command: {argument}",)).into());
            }

            None => {
                return Err(invalid("Missing command: analyze or prepare").into());
            }
        };

        let repository = arguments
            .next()
            .ok_or_else(|| invalid("Missing repository"))?;

        let revision = arguments
            .next()
            .ok_or_else(|| invalid("Missing revision"))?;

        let mut base_repository = None;
        let mut base_revision = None;
        let mut failure_mode = FailureMode::Warning;

        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--base" => {
                    if base_repository.is_some() {
                        return Err(invalid("--base may only be specified once").into());
                    }

                    base_repository = Some(
                        arguments
                            .next()
                            .ok_or_else(|| invalid("Missing repository after --base"))?,
                    );

                    base_revision = Some(
                        arguments
                            .next()
                            .ok_or_else(|| invalid("Missing revision after --base repository"))?,
                    );
                }

                "--mode" => {
                    let value = arguments
                        .next()
                        .ok_or_else(|| invalid("Missing value after --mode"))?;

                    failure_mode = FailureMode::parse(&value)?;
                }

                "--help" | "-h" => {
                    print_help();
                    process::exit(0);
                }

                argument => {
                    return Err(invalid(format!("Unknown argument: {argument}",)).into());
                }
            }
        }

        if matches!(action, CliAction::Prepare) && base_repository.is_some() {
            return Err(invalid("--base is only supported by analyze").into());
        }

        Ok(Self {
            action,
            repository,
            revision,
            base_repository,
            base_revision,
            failure_mode,
        })
    }

    pub(crate) fn action(&self) -> CliAction {
        self.action
    }

    pub(crate) fn repository(&self) -> &str {
        &self.repository
    }

    pub(crate) fn revision(&self) -> &str {
        &self.revision
    }

    pub(crate) fn base_repository(&self) -> Option<&str> {
        self.base_repository.as_deref()
    }

    pub(crate) fn base_revision(&self) -> Option<&str> {
        self.base_revision.as_deref()
    }

    pub(crate) fn failure_mode(&self) -> FailureMode {
        self.failure_mode
    }

    pub(crate) fn run(&self) -> Result<()> {
        match self.action() {
            CliAction::Analyze => self.failure_mode().handle(self.analyze()),
            CliAction::Prepare => self.prepare(),
        }
    }

    fn analyze(&self) -> Result<()> {
        let comparison = self.base_repository().is_some();

        let repository = match (self.base_repository(), self.base_revision()) {
            (Some(base_repository), Some(base_revision)) => GitRepository::open_comparison(
                self.repository(),
                self.revision(),
                base_repository,
                base_revision,
            )?,

            (None, None) => GitRepository::open(self.repository(), self.revision())?,

            _ => {
                return Err(invalid("Incomplete comparison base").into());
            }
        };

        let analyzer = ReleaseAnalyzer::new(repository)?;

        let plan = if comparison {
            analyzer.analyze_comparison()?
        } else {
            analyzer.analyze()?
        };

        plan.print();

        Ok(())
    }

    fn prepare(&self) -> Result<()> {
        let repository = GitRepository::open(self.repository(), self.revision())?;

        let workspace_root = repository
            .workspace_root()
            .ok_or_else(|| invalid("prepare requires a local repository workspace"))?
            .to_path_buf();

        let local = LocalGitRepository::open(&workspace_root)?;

        if local.resolve_revision("HEAD")? != repository.revision() {
            return Err(
                invalid("Preparation requires the analyzed revision to be checked out").into(),
            );
        }

        let revision = repository.revision().to_owned();
        let plan = ReleaseAnalyzer::new(repository)?.analyze()?;

        ReleasePreparer::new(plan, workspace_root, revision).prepare()
    }
}

fn print_help() {
    println!(
        "\
Usage:
  release-manager analyze <repository> <revision>
  release-manager analyze <repository> <revision> --base <repository> <revision>
  release-manager prepare <repository> <revision>

Options:
  --base <repository> <revision>
      Stop analysis at this Git revision.
      The base must be an ancestor of the analyzed revision.

  --mode <warning|error>
      Controls failures during analysis.
      warning is the default and exits successfully after reporting the problem.
      error propagates the failure.

Examples:
  release-manager analyze . HEAD

  release-manager analyze \
    https://github.com/owner/project.git \
    refs/heads/main

  release-manager analyze \
    https://github.com/owner/project.git \
    refs/heads/feature/example \
    --base \
    https://github.com/owner/project.git \
    refs/heads/main

  release-manager analyze \
    . \
    HEAD \
    --base \
    https://github.com/owner/project.git \
    refs/heads/main \
    --mode error
"
    );
}
