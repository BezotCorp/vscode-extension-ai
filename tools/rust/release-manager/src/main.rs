mod analyzer;
mod cli;
mod command;
mod commit;
mod discovery;
mod file_change;
mod git_repository;
mod manifest;
mod preparer;
mod release_plan;
mod release_unit;
mod release_unit_history;
mod release_unit_kind;
mod relevant_change;
mod version_bump;

use std::error::Error;

use analyzer::ReleaseAnalyzer;
use cli::Cli;
use command::Command;
use git_repository::GitRepository;
use preparer::ReleasePreparer;

pub(crate) type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub(crate) fn invalid(message: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message.into())
}

fn run() -> Result<()> {
    let cli = Cli::parse()?;

    match cli.command() {
        Command::Analyze => {
            let repository = GitRepository::open(cli.repository(), cli.revision())?;
            let plan = ReleaseAnalyzer::new(repository)?.analyze()?;
            plan.print();
        }
        Command::Prepare => {
            let repository = GitRepository::open(cli.repository(), cli.revision())?;
            let plan = ReleaseAnalyzer::new(repository)?.analyze()?;
            ReleasePreparer::new(plan).prepare()?;
        }
    }

    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("release-manager: {error}");
        std::process::exit(1);
    }
}
