use std::path::{Path, PathBuf};

use crate::Result;
use crate::commit::Commit;
use crate::remote_comparison::RemoteComparison;
use crate::remote_provider::RemoteProvider;

pub(crate) struct RemoteRepository {
    provider: RemoteProvider,
}

impl RemoteRepository {
    pub(crate) fn open(source: &str) -> Result<Self> {
        Ok(Self {
            provider: RemoteProvider::open(source)?,
        })
    }

    pub(crate) fn same_source(left: &str, right: &str) -> bool {
        RemoteProvider::same_source(left, right)
    }

    pub(crate) fn matches_source(&self, source: &str) -> bool {
        self.provider.matches_source(source)
    }

    pub(crate) fn local_revision_hint(&self, revision: &str) -> Option<String> {
        self.provider.local_revision_hint(revision)
    }

    pub(crate) fn resolve_revision(&self, revision: &str) -> Result<String> {
        self.provider.resolve_revision(revision)
    }

    pub(crate) fn head_files(&self, revision: &str) -> Result<Vec<PathBuf>> {
        self.provider.head_files(revision)
    }

    pub(crate) fn history_revisions(&self, revision: &str) -> Result<Vec<String>> {
        self.provider.history_revisions(revision)
    }

    pub(crate) fn comparison(&self, base: &str, target: &str) -> Result<RemoteComparison> {
        self.provider.comparison(base, target)
    }

    pub(crate) fn show_file_at(&self, revision: &str, path: &Path) -> Result<Option<String>> {
        self.provider.show_file_at(revision, path)
    }

    pub(crate) fn commit(&self, revision: &str) -> Result<Commit> {
        self.provider.commit(revision)
    }
}
