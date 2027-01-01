mod analyzer;
mod cli;
mod cli_action;
mod commit;
mod discovery;
mod failure_mode;
mod file_change;
mod git_repository;
mod github_provider;
mod local_git_repository;
mod manifest;
mod prepared_file;
mod preparer;
mod release_plan;
mod release_unit;
mod release_unit_history;
mod release_unit_kind;
mod relevant_change;
mod remote_comparison;
mod remote_provider;
mod remote_repository;
mod repository_backend;
mod version_bump;

use std::{error::Error, io, process, result};

use cli::Cli;

pub(crate) type Result<T> = result::Result<T, Box<dyn Error>>;

pub(crate) fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn run() -> Result<()> {
    Cli::parse()?.run()
}

fn main() {
    if let Err(error) = run() {
        eprintln!("release-manager: {error}");
        process::exit(1);
    }
}
