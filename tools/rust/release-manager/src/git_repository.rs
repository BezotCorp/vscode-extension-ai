use std::path::{Path, PathBuf};

use crate::Result;
use crate::commit::Commit;
use crate::repository_backend::RepositoryBackend;

#[derive(Debug)]
pub(crate) struct GitRepository {
    backend: RepositoryBackend,
    revision: String,
    base_revision: Option<String>,
}

impl GitRepository {
    pub(crate) fn open(source: &str, revision: &str) -> Result<Self> {
        let (backend, revision) = RepositoryBackend::open(source, revision)?;

        Ok(Self {
            backend,
            revision,
            base_revision: None,
        })
    }

    pub(crate) fn open_comparison(
        source: &str,
        revision: &str,
        base_source: &str,
        base_revision: &str,
    ) -> Result<Self> {
        let (backend, revision, base_revision) =
            RepositoryBackend::open_comparison(source, revision, base_source, base_revision)?;

        Ok(Self {
            backend,
            revision,
            base_revision: Some(base_revision),
        })
    }

    pub(crate) fn revision(&self) -> &str {
        &self.revision
    }

    pub(crate) fn base_revision(&self) -> Option<&str> {
        self.base_revision.as_deref()
    }

    pub(crate) fn workspace_root(&self) -> Option<&Path> {
        self.backend.workspace_root()
    }

    pub(crate) fn head_files(&self) -> Result<Vec<PathBuf>> {
        self.backend.head_files(self.revision())
    }

    pub(crate) fn history_revisions(&self) -> Result<Vec<String>> {
        match self.base_revision() {
            Some(base) => self.backend.comparison_revisions(base, self.revision()),

            None => self.backend.history_revisions(self.revision()),
        }
    }

    pub(crate) fn show_file_at(&self, revision: &str, path: &Path) -> Result<Option<String>> {
        self.backend.show_file_at(revision, path)
    }

    pub(crate) fn commit(&self, revision: &str) -> Result<Commit> {
        self.backend.commit(revision)
    }
}
