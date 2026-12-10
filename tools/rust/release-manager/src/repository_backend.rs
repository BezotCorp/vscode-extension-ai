use std::path::{Path, PathBuf};

use crate::commit::Commit;
use crate::github_repository::GitHubRepository;
use crate::local_git_repository::LocalGitRepository;
use crate::{Result, invalid};

#[derive(Debug)]
pub(crate) enum RepositoryBackend {
    Local(LocalGitRepository),
    GitHub(GitHubRepository),
}

impl RepositoryBackend {
    pub(crate) fn open(source: &str, revision: &str) -> Result<(Self, String)> {
        let path = Path::new(source);

        if path.exists() {
            let repository = LocalGitRepository::open(path)?;

            let revision = repository.resolve_revision(revision)?;

            return Ok((Self::Local(repository), revision));
        }

        if let Some(repository) = LocalGitRepository::current_for_github(source)
            && let Ok(revision) = repository.resolve_revision(revision)
        {
            return Ok((Self::Local(repository), revision));
        }

        let repository = GitHubRepository::open(source)?;

        let revision = repository.resolve_revision(revision)?;

        Ok((Self::GitHub(repository), revision))
    }

    pub(crate) fn open_comparison(
        source: &str,
        revision: &str,
        base_source: &str,
        base_revision: &str,
    ) -> Result<(Self, String, String)> {
        let source_path = Path::new(source);

        let base_path = Path::new(base_source);

        if source_path.exists() {
            let repository = LocalGitRepository::open(source_path)?;

            let revision = repository.resolve_revision(revision)?;

            if base_path.exists() {
                let base_repository = LocalGitRepository::open(base_path)?;

                if repository.root() != base_repository.root() {
                    return Err(invalid(
                        "Local comparison requires both revisions to belong to the same repository",
                    )
                    .into());
                }

                let base_revision = repository.resolve_revision(base_revision)?;

                return validate_local(repository, revision, base_revision);
            }

            if repository.matches_github(base_source)? {
                let github = GitHubRepository::open(base_source)?;

                let base_revision = github.resolve_revision(base_revision)?;

                if !repository.has_revision(&base_revision) {
                    return Err(
                        invalid(format!(
                            "GitHub base {base_revision} is not available in the local repository history",
                        ))
                        .into(),
                    );
                }

                return validate_local(repository, revision, base_revision);
            }

            return Err(invalid(
                "Local target and remote base do not identify the same repository",
            )
            .into());
        }

        if GitHubRepository::same_repository(source, base_source) {
            if let Some(repository) = LocalGitRepository::current_for_github(source) {
                let local_target = repository.resolve_revision(revision);

                let local_base = repository.resolve_revision(base_revision);

                if let (Ok(revision), Ok(base_revision)) = (local_target, local_base) {
                    return validate_local(repository, revision, base_revision);
                }
            }

            let repository = GitHubRepository::open(source)?;

            let revision = repository.resolve_revision(revision)?;

            let base_revision = repository.resolve_revision(base_revision)?;

            if !repository.is_ancestor(&base_revision, &revision)? {
                return Err(invalid(format!(
                    "Base {base_revision} is not an ancestor of target {revision}",
                ))
                .into());
            }

            return Ok((Self::GitHub(repository), revision, base_revision));
        }

        if base_path.exists() {
            let local = LocalGitRepository::open(base_path)?;

            if !local.matches_github(source)? {
                return Err(invalid(
                    "Remote target and local base do not identify the same repository",
                )
                .into());
            }

            let base_revision = local.resolve_revision(base_revision)?;

            let github = GitHubRepository::open(source)?;

            let revision = github.resolve_revision(revision)?;

            let remote_base = github.resolve_revision(&base_revision)?;

            if remote_base != base_revision {
                return Err(
                    invalid("Local base commit does not exist on the remote repository").into(),
                );
            }

            if !github.is_ancestor(&base_revision, &revision)? {
                return Err(invalid(format!(
                    "Base {base_revision} is not an ancestor of target {revision}",
                ))
                .into());
            }

            return Ok((Self::GitHub(github), revision, base_revision));
        }

        Err(
            invalid("Comparison repositories cannot be related without synchronizing Git state")
                .into(),
        )
    }

    pub(crate) fn workspace_root(&self) -> Option<&Path> {
        match self {
            Self::Local(repository) => Some(repository.root()),

            Self::GitHub(_) => None,
        }
    }

    pub(crate) fn head_files(&self, revision: &str) -> Result<Vec<PathBuf>> {
        match self {
            Self::Local(repository) => repository.head_files(revision),

            Self::GitHub(repository) => repository.head_files(revision),
        }
    }

    pub(crate) fn history_revisions(&self, revision: &str) -> Result<Vec<String>> {
        match self {
            Self::Local(repository) => repository.history_revisions(revision),

            Self::GitHub(repository) => repository.history_revisions(revision),
        }
    }

    pub(crate) fn comparison_revisions(&self, base: &str, target: &str) -> Result<Vec<String>> {
        match self {
            Self::Local(repository) => repository.comparison_revisions(base, target),

            Self::GitHub(repository) => repository.comparison_revisions(base, target),
        }
    }

    pub(crate) fn show_file_at(&self, revision: &str, path: &Path) -> Result<Option<String>> {
        match self {
            Self::Local(repository) => repository.show_file_at(revision, path),

            Self::GitHub(repository) => repository.show_file_at(revision, path),
        }
    }

    pub(crate) fn commit(&self, revision: &str) -> Result<Commit> {
        match self {
            Self::Local(repository) => repository.commit(revision),

            Self::GitHub(repository) => repository.commit(revision),
        }
    }
}

fn validate_local(
    repository: LocalGitRepository,
    revision: String,
    base_revision: String,
) -> Result<(RepositoryBackend, String, String)> {
    if !repository.is_ancestor(&base_revision, &revision)? {
        return Err(invalid(format!(
            "Base {base_revision} is not an ancestor of target {revision}",
        ))
        .into());
    }

    Ok((
        RepositoryBackend::Local(repository),
        revision,
        base_revision,
    ))
}
