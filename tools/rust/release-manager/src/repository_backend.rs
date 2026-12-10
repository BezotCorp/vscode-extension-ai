use std::path::{Path, PathBuf};

use crate::commit::Commit;
use crate::local_git_repository::LocalGitRepository;
use crate::remote_repository::RemoteRepository;
use crate::{Result, invalid};

pub(crate) enum RepositoryBackend {
    Local(LocalGitRepository),
    Remote(RemoteRepository),
}

impl RepositoryBackend {
    pub(crate) fn open(source: &str, revision: &str) -> Result<(Self, String)> {
        let path = Path::new(source);

        if path.exists() {
            let repository = LocalGitRepository::open(path)?;

            let revision = repository.resolve_revision(revision)?;

            return Ok((Self::Local(repository), revision));
        }

        let remote = RemoteRepository::open(source)?;

        if let Some(repository) = current_matching(&remote)?
            && let Some(revision) = resolve_available_local(&repository, &remote, revision)
        {
            return Ok((Self::Local(repository), revision));
        }

        let revision = remote.resolve_revision(revision)?;

        Ok((Self::Remote(remote), revision))
    }

    pub(crate) fn open_comparison(
        source: &str,
        revision: &str,
        base_source: &str,
        base_revision: &str,
    ) -> Result<(Self, String, String, Option<Vec<String>>)> {
        let source_path = Path::new(source);

        let base_path = Path::new(base_source);

        if source_path.exists() {
            return open_local_target(source_path, revision, base_source, base_revision);
        }

        let remote = RemoteRepository::open(source)?;

        if base_path.exists() {
            return open_remote_target_local_base(remote, revision, base_path, base_revision);
        }

        if !RemoteRepository::same_source(source, base_source) {
            return Err(invalid(
                "Remote comparison requires both revisions to belong to the same remote repository",
            )
            .into());
        }

        if let Some(repository) = current_matching(&remote)? {
            let local_target = resolve_available_local(&repository, &remote, revision);

            let local_base = resolve_available_local(&repository, &remote, base_revision);

            if let (Some(revision), Some(base_revision)) = (local_target, local_base) {
                return validate_local(repository, revision, base_revision);
            }
        }

        let comparison = remote.comparison(base_revision, revision)?;

        let (base_revision, revision, revisions) = comparison.into_parts();

        Ok((
            Self::Remote(remote),
            revision,
            base_revision,
            Some(revisions),
        ))
    }

    pub(crate) fn workspace_root(&self) -> Option<&Path> {
        match self {
            Self::Local(repository) => Some(repository.root()),

            Self::Remote(_) => None,
        }
    }

    pub(crate) fn head_files(&self, revision: &str) -> Result<Vec<PathBuf>> {
        match self {
            Self::Local(repository) => repository.head_files(revision),

            Self::Remote(repository) => repository.head_files(revision),
        }
    }

    pub(crate) fn history_revisions(&self, revision: &str) -> Result<Vec<String>> {
        match self {
            Self::Local(repository) => repository.history_revisions(revision),

            Self::Remote(repository) => repository.history_revisions(revision),
        }
    }

    pub(crate) fn comparison_revisions(&self, base: &str, target: &str) -> Result<Vec<String>> {
        match self {
            Self::Local(repository) => repository.comparison_revisions(base, target),

            Self::Remote(_) => Err(invalid("Remote comparison revisions were not prepared").into()),
        }
    }

    pub(crate) fn show_file_at(&self, revision: &str, path: &Path) -> Result<Option<String>> {
        match self {
            Self::Local(repository) => repository.show_file_at(revision, path),

            Self::Remote(repository) => repository.show_file_at(revision, path),
        }
    }

    pub(crate) fn commit(&self, revision: &str) -> Result<Commit> {
        match self {
            Self::Local(repository) => repository.commit(revision),

            Self::Remote(repository) => repository.commit(revision),
        }
    }
}

fn open_local_target(
    source: &Path,
    revision: &str,
    base_source: &str,
    base_revision: &str,
) -> Result<(RepositoryBackend, String, String, Option<Vec<String>>)> {
    let repository = LocalGitRepository::open(source)?;

    let revision = repository.resolve_revision(revision)?;

    let base_path = Path::new(base_source);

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

    let remote = RemoteRepository::open(base_source)?;

    if !local_matches_remote(&repository, &remote)? {
        return Err(
            invalid("Local target and remote base do not identify the same repository").into(),
        );
    }

    if let Some(base_revision) = resolve_available_local(&repository, &remote, base_revision) {
        return validate_local(repository, revision, base_revision);
    }

    let base_revision = remote.resolve_revision(base_revision)?;

    if !repository.has_revision(&base_revision) {
        return Err(invalid(format!(
            "Remote base {base_revision} is not available in the local repository history",
        ))
        .into());
    }

    validate_local(repository, revision, base_revision)
}

fn open_remote_target_local_base(
    remote: RemoteRepository,
    revision: &str,
    base_path: &Path,
    base_revision: &str,
) -> Result<(RepositoryBackend, String, String, Option<Vec<String>>)> {
    let local = LocalGitRepository::open(base_path)?;

    if !local_matches_remote(&local, &remote)? {
        return Err(
            invalid("Remote target and local base do not identify the same repository").into(),
        );
    }

    let base_revision = local.resolve_revision(base_revision)?;

    if let Some(target_revision) = resolve_available_local(&local, &remote, revision) {
        return validate_local(local, target_revision, base_revision);
    }

    let comparison = remote.comparison(&base_revision, revision)?;

    let (remote_base, target_revision, revisions) = comparison.into_parts();

    if remote_base != base_revision {
        return Err(invalid("Local base is not the remote comparison base").into());
    }

    Ok((
        RepositoryBackend::Remote(remote),
        target_revision,
        base_revision,
        Some(revisions),
    ))
}

fn current_matching(remote: &RemoteRepository) -> Result<Option<LocalGitRepository>> {
    let repository = match LocalGitRepository::current() {
        Ok(repository) => repository,
        Err(_) => return Ok(None),
    };

    if local_matches_remote(&repository, remote)? {
        Ok(Some(repository))
    } else {
        Ok(None)
    }
}

fn local_matches_remote(local: &LocalGitRepository, remote: &RemoteRepository) -> Result<bool> {
    let Some(origin) = local.origin_url()? else {
        return Ok(false);
    };

    Ok(remote.matches_source(&origin))
}

fn resolve_available_local(
    local: &LocalGitRepository,
    remote: &RemoteRepository,
    revision: &str,
) -> Option<String> {
    if let Ok(revision) = local.resolve_revision(revision) {
        return Some(revision);
    }

    if let Ok(revision) = local.resolve_origin_revision(revision) {
        return Some(revision);
    }

    let hint = remote.local_revision_hint(revision)?;

    if local.has_revision(&hint) {
        Some(hint)
    } else {
        None
    }
}

fn validate_local(
    repository: LocalGitRepository,
    revision: String,
    base_revision: String,
) -> Result<(RepositoryBackend, String, String, Option<Vec<String>>)> {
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
        None,
    ))
}
