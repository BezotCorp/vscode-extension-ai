use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::commit::Commit;
use crate::file_change::FileChange;
use crate::{Result, invalid};

static TEMPORARY_REPOSITORY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub(crate) struct GitRepository {
    root: PathBuf,
    revision: String,
    base_revision: Option<String>,
    temporary: bool,
}

impl GitRepository {
    pub(crate) fn open(source: &str, revision: &str) -> Result<Self> {
        let path = Path::new(source);

        if path.exists() {
            Self::open_local(path, revision)
        } else {
            Self::open_remote(source, revision)
        }
    }

    pub(crate) fn open_comparison(
        source: &str,
        revision: &str,
        base_source: &str,
        base_revision: &str,
    ) -> Result<Self> {
        let root = temporary_repository_path()?;

        fs::create_dir_all(&root)?;

        let result =
            initialize_comparison_repository(&root, source, revision, base_source, base_revision);

        match result {
            Ok((revision, base_revision)) => Ok(Self {
                root,
                revision,
                base_revision: Some(base_revision),
                temporary: true,
            }),

            Err(error) => {
                let _ = fs::remove_dir_all(&root);
                Err(error)
            }
        }
    }

    pub(crate) fn revision(&self) -> &str {
        &self.revision
    }

    pub(crate) fn base_revision(&self) -> Option<&str> {
        self.base_revision.as_deref()
    }

    pub(crate) fn head_files(&self) -> Result<Vec<PathBuf>> {
        let output = self.git(&["ls-tree", "-r", "--name-only", self.revision()])?;

        Ok(output
            .lines()
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect())
    }

    pub(crate) fn history_revisions(&self) -> Result<Vec<String>> {
        let output = self.git(&["rev-list", "--topo-order", self.revision()])?;

        Ok(output
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect())
    }

    pub(crate) fn show_file_at(&self, revision: &str, path: &Path) -> Result<Option<String>> {
        let specification = format!("{revision}:{}", path.to_string_lossy(),);

        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["show", &specification])
            .output()?;

        if !output.status.success() {
            return Ok(None);
        }

        Ok(Some(String::from_utf8(output.stdout)?))
    }

    pub(crate) fn commit(&self, revision: &str) -> Result<Commit> {
        let metadata = self.git(&["show", "-s", "--format=%H%x1f%P%x1f%s%x1f%b", revision])?;

        let mut fields = metadata.trim().splitn(4, '\x1f');

        let sha = fields
            .next()
            .ok_or_else(|| invalid("Missing commit SHA"))?
            .trim()
            .to_owned();

        let parents = fields
            .next()
            .ok_or_else(|| invalid("Missing commit parents"))?
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();

        let subject = fields
            .next()
            .ok_or_else(|| invalid("Missing commit subject"))?
            .trim()
            .to_owned();

        let body = fields.next().unwrap_or_default().trim().to_owned();

        let changes = if parents.len() > 1 {
            Vec::new()
        } else {
            self.commit_changes(&sha, parents.first().map(String::as_str))?
        };

        Ok(Commit::new(sha, parents, subject, body, changes))
    }

    fn open_local(path: &Path, revision: &str) -> Result<Self> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["rev-parse", "--show-toplevel"])
            .output()?;

        if !output.status.success() {
            return Err(invalid(format!("Not a Git repository: {}", path.display(),)).into());
        }

        let root = PathBuf::from(String::from_utf8(output.stdout)?.trim());

        let revision = resolve_revision(&root, revision)?;

        Ok(Self {
            root,
            revision,
            base_revision: None,
            temporary: false,
        })
    }

    fn open_remote(source: &str, revision: &str) -> Result<Self> {
        let root = temporary_repository_path()?;

        fs::create_dir_all(&root)?;

        if let Err(error) = initialize_remote_repository(&root, source, revision) {
            let _ = fs::remove_dir_all(&root);
            return Err(error);
        }

        let revision = match resolve_revision(&root, "FETCH_HEAD") {
            Ok(revision) => revision,
            Err(error) => {
                let _ = fs::remove_dir_all(&root);

                return Err(error);
            }
        };

        Ok(Self {
            root,
            revision,
            base_revision: None,
            temporary: true,
        })
    }

    fn commit_changes(&self, commit: &str, parent: Option<&str>) -> Result<Vec<FileChange>> {
        let output = match parent {
            Some(parent) => self.git(&[
                "diff-tree",
                "--no-commit-id",
                "--name-status",
                "-r",
                "-M",
                parent,
                commit,
            ])?,

            None => self.git(&[
                "diff-tree",
                "--root",
                "--no-commit-id",
                "--name-status",
                "-r",
                "-M",
                commit,
            ])?,
        };

        parse_changes(&output)
    }

    fn git(&self, arguments: &[&str]) -> Result<String> {
        run_git(Some(&self.root), arguments)
    }
}

impl Drop for GitRepository {
    fn drop(&mut self) {
        if self.temporary {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

fn initialize_comparison_repository(
    root: &Path,
    source: &str,
    revision: &str,
    base_source: &str,
    base_revision: &str,
) -> Result<(String, String)> {
    run_git(None, &["init", "--bare", root.to_string_lossy().as_ref()])?;

    let source = normalize_source(source)?;
    let base_source = normalize_source(base_source)?;

    run_git(Some(root), &["fetch", "--no-tags", &source, revision])?;

    let revision = resolve_revision(root, "FETCH_HEAD")?;

    run_git(
        Some(root),
        &["fetch", "--no-tags", &base_source, base_revision],
    )?;

    let base_revision = resolve_revision(root, "FETCH_HEAD")?;

    if !is_ancestor(root, &base_revision, &revision)? {
        return Err(invalid(format!(
            "Base {base_revision} is not an ancestor of target {revision}",
        ))
        .into());
    }

    Ok((revision, base_revision))
}

fn normalize_source(source: &str) -> Result<String> {
    let path = Path::new(source);

    if path.exists() {
        return Ok(path.canonicalize()?.to_string_lossy().into_owned());
    }

    Ok(source.to_owned())
}

fn is_ancestor(repository: &Path, ancestor: &str, descendant: &str) -> Result<bool> {
    let status = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(["merge-base", "--is-ancestor", ancestor, descendant])
        .status()?;

    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),

        _ => Err(invalid("Unable to determine Git ancestry").into()),
    }
}

fn initialize_remote_repository(root: &Path, source: &str, revision: &str) -> Result<()> {
    run_git(None, &["init", "--bare", root.to_string_lossy().as_ref()])?;

    run_git(Some(root), &["remote", "add", "origin", source])?;

    run_git(Some(root), &["fetch", "--no-tags", "origin", revision])?;

    Ok(())
}

fn resolve_revision(repository: &Path, revision: &str) -> Result<String> {
    let commit_expression = format!("{revision}^{{commit}}");

    let output = run_git(
        Some(repository),
        &["rev-parse", "--verify", &commit_expression],
    )?;

    let resolved = output.trim();

    if resolved.is_empty() {
        return Err(invalid(format!("Cannot resolve Git revision: {revision}",)).into());
    }

    Ok(resolved.to_owned())
}

fn temporary_repository_path() -> Result<PathBuf> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| invalid(error.to_string()))?
        .as_nanos();

    let sequence = TEMPORARY_REPOSITORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);

    Ok(std::env::temp_dir().join(format!(
        "release-manager-{}-{timestamp}-{sequence}",
        std::process::id(),
    )))
}

fn run_git(repository: Option<&Path>, arguments: &[&str]) -> Result<String> {
    let mut command = Command::new("git");

    if let Some(repository) = repository {
        command.arg("-C").arg(repository);
    }

    let output = command.args(arguments).output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();

        let message = if stderr.is_empty() {
            format!("Git command failed: git {}", arguments.join(" "),)
        } else {
            stderr
        };

        return Err(invalid(message).into());
    }

    Ok(String::from_utf8(output.stdout)?)
}

fn parse_changes(content: &str) -> Result<Vec<FileChange>> {
    let mut changes = Vec::new();

    for line in content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let mut fields = line.split('\t');

        let status = fields
            .next()
            .ok_or_else(|| invalid("Missing Git change status"))?;

        if status.starts_with('R') {
            let old = fields
                .next()
                .ok_or_else(|| invalid("Missing rename source"))?;

            let new = fields
                .next()
                .ok_or_else(|| invalid("Missing rename destination"))?;

            changes.push(FileChange::Renamed {
                old: PathBuf::from(old),
                new: PathBuf::from(new),
            });

            continue;
        }

        let path = fields
            .next()
            .ok_or_else(|| invalid("Missing changed path"))?;

        changes.push(FileChange::Changed(PathBuf::from(path)));
    }

    Ok(changes)
}
