use std::path::{Path, PathBuf};

use crate::commit::Commit;
use crate::github_provider::GitHubProvider;
use crate::remote_comparison::RemoteComparison;
use crate::{Result, invalid};

pub(crate) enum RemoteProvider {
    GitHub(GitHubProvider),
}

impl RemoteProvider {
    pub(crate) fn open(source: &str) -> Result<Self> {
        if GitHubProvider::supports(source) {
            return Ok(Self::GitHub(GitHubProvider::open(source)?));
        }

        Err(invalid(format!("Unsupported remote repository source: {source}",)).into())
    }

    pub(crate) fn same_source(left: &str, right: &str) -> bool {
        GitHubProvider::same_source(left, right)
    }

    pub(crate) fn matches_source(&self, source: &str) -> bool {
        match self {
            Self::GitHub(provider) => provider.matches_source(source),
        }
    }

    pub(crate) fn local_revision_hint(&self, revision: &str) -> Option<String> {
        match self {
            Self::GitHub(provider) => provider.local_revision_hint(revision),
        }
    }

    pub(crate) fn resolve_revision(&self, revision: &str) -> Result<String> {
        match self {
            Self::GitHub(provider) => provider.resolve_revision(revision),
        }
    }

    pub(crate) fn head_files(&self, revision: &str) -> Result<Vec<PathBuf>> {
        match self {
            Self::GitHub(provider) => provider.head_files(revision),
        }
    }

    pub(crate) fn history_revisions(&self, revision: &str) -> Result<Vec<String>> {
        match self {
            Self::GitHub(provider) => provider.history_revisions(revision),
        }
    }

    pub(crate) fn comparison(&self, base: &str, target: &str) -> Result<RemoteComparison> {
        match self {
            Self::GitHub(provider) => provider.comparison(base, target),
        }
    }

    pub(crate) fn show_file_at(&self, revision: &str, path: &Path) -> Result<Option<String>> {
        match self {
            Self::GitHub(provider) => provider.show_file_at(revision, path),
        }
    }

    pub(crate) fn commit(&self, revision: &str) -> Result<Commit> {
        match self {
            Self::GitHub(provider) => provider.commit(revision),
        }
    }
}
