use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::commit::Commit;
use crate::file_change::FileChange;
use crate::github_repository;
use crate::{Result, invalid};

#[derive(Debug)]
pub(crate) struct LocalGitRepository {
    root: PathBuf,
}

impl LocalGitRepository {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["rev-parse", "--show-toplevel"])
            .output()?;

        if !output.status.success() {
            return Err(invalid(format!("Not a Git repository: {}", path.display(),)).into());
        }

        Ok(Self {
            root: PathBuf::from(String::from_utf8(output.stdout)?.trim()),
        })
    }

    pub(crate) fn current() -> Result<Self> {
        Self::open(Path::new("."))
    }

    pub(crate) fn current_for_github(source: &str) -> Option<Self> {
        let repository = Self::current().ok()?;

        if repository.matches_github(source).unwrap_or(false) {
            Some(repository)
        } else {
            None
        }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn matches_github(&self, source: &str) -> Result<bool> {
        let expected = github_repository::identity(source)?;

        if let Ok(actual) = env::var("GITHUB_REPOSITORY") {
            let action_source = format!("https://github.com/{actual}.git",);

            if github_repository::identity(&action_source)
                .is_ok_and(|identity| identity == expected)
            {
                return Ok(true);
            }
        }

        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["remote", "get-url", "origin"])
            .output()?;

        if !output.status.success() {
            return Ok(false);
        }

        let remote = String::from_utf8(output.stdout)?;

        Ok(github_repository::identity(remote.trim()).is_ok_and(|identity| identity == expected))
    }

    pub(crate) fn resolve_revision(&self, revision: &str) -> Result<String> {
        let expression = format!("{revision}^{{commit}}");

        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["rev-parse", "--verify", &expression])
            .output()?;

        if !output.status.success() {
            return Err(invalid(format!("Cannot resolve local Git revision: {revision}",)).into());
        }

        let revision = String::from_utf8(output.stdout)?.trim().to_owned();

        if revision.is_empty() {
            return Err(invalid("Resolved local Git revision is empty").into());
        }

        Ok(revision)
    }

    pub(crate) fn has_revision(&self, revision: &str) -> bool {
        self.resolve_revision(revision).is_ok()
    }

    pub(crate) fn head_files(&self, revision: &str) -> Result<Vec<PathBuf>> {
        let output = self.git(&["ls-tree", "-r", "--name-only", revision])?;

        Ok(output
            .lines()
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect())
    }

    pub(crate) fn history_revisions(&self, revision: &str) -> Result<Vec<String>> {
        let output = self.git(&["rev-list", "--topo-order", revision])?;

        Ok(parse_revisions(&output))
    }

    pub(crate) fn comparison_revisions(&self, base: &str, target: &str) -> Result<Vec<String>> {
        let excluded_base = format!("^{base}");

        let output = self.git(&["rev-list", "--topo-order", target, &excluded_base])?;

        let mut revisions = parse_revisions(&output);

        revisions.push(base.to_owned());

        Ok(revisions)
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

    pub(crate) fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool> {
        let status = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["merge-base", "--is-ancestor", ancestor, descendant])
            .status()?;

        match status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),

            _ => Err(invalid("Unable to determine local Git ancestry").into()),
        }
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
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(arguments)
            .output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();

            return Err(invalid(if stderr.is_empty() {
                format!("Git command failed: git {}", arguments.join(" "),)
            } else {
                stderr
            })
            .into());
        }

        Ok(String::from_utf8(output.stdout)?)
    }
}

fn parse_revisions(content: &str) -> Vec<String> {
    content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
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
