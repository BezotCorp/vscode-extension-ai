use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::commit::Commit;
use crate::file_change::FileChange;
use crate::remote_comparison::RemoteComparison;
use crate::{Result, invalid};

pub(crate) struct GitHubProvider {
    owner: String,
    repository: String,
}

impl GitHubProvider {
    pub(crate) fn supports(source: &str) -> bool {
        identity(source).is_ok()
    }

    pub(crate) fn open(source: &str) -> Result<Self> {
        let (owner, repository) = identity(source)?;

        Ok(Self { owner, repository })
    }

    pub(crate) fn same_source(left: &str, right: &str) -> bool {
        match (identity(left), identity(right)) {
            (Ok(left), Ok(right)) => left == right,

            _ => false,
        }
    }

    pub(crate) fn local_revision_hint(&self, revision: &str) -> Option<String> {
        let repository = env::var("GITHUB_REPOSITORY").ok()?;

        let source = format!("https://github.com/{repository}.git",);

        if !self.matches_source(&source) {
            return None;
        }

        let github_ref = env::var("GITHUB_REF").ok()?;

        if normalize_revision(&github_ref) != normalize_revision(revision) {
            return None;
        }

        env::var("GITHUB_SHA").ok()
    }

    pub(crate) fn matches_source(&self, source: &str) -> bool {
        identity(source)
            .is_ok_and(|identity| identity == (self.owner.clone(), self.repository.clone()))
    }

    pub(crate) fn resolve_revision(&self, revision: &str) -> Result<String> {
        let revision = normalize_revision(revision);

        let document = self.json(&format!("/commits/{}", encode_component(revision),))?;

        document
            .get("sha")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| {
                invalid(format!("GitHub revision cannot be resolved: {revision}",)).into()
            })
    }

    pub(crate) fn head_files(&self, revision: &str) -> Result<Vec<PathBuf>> {
        Ok(self.tree_entries(revision)?.into_keys().collect())
    }

    fn tree_entries(&self, revision: &str) -> Result<BTreeMap<PathBuf, (String, String)>> {
        let commit = self.json(&format!("/commits/{}", encode_component(revision),))?;

        let tree = commit
            .get("commit")
            .and_then(|value| value.get("tree"))
            .and_then(|value| value.get("sha"))
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("GitHub commit has no tree SHA"))?;

        let document = self.json(&format!(
            "/git/trees/{}?recursive=1",
            encode_component(tree),
        ))?;

        if document
            .get("truncated")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            return Err(invalid("GitHub tree response is truncated").into());
        }

        let entries = document
            .get("tree")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("GitHub tree response has no tree"))?;

        let mut files = BTreeMap::new();

        for entry in entries {
            if entry.get("type").and_then(Value::as_str) != Some("blob") {
                continue;
            }

            let field = |key| {
                entry
                    .get(key)
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid(format!("Missing GitHub tree entry field {key}")))
            };
            files.insert(
                PathBuf::from(field("path")?),
                (field("sha")?.to_owned(), field("mode")?.to_owned()),
            );
        }

        Ok(files)
    }

    pub(crate) fn history_revisions(&self, revision: &str) -> Result<Vec<String>> {
        let mut revisions = Vec::new();

        let mut page = 1usize;

        loop {
            let document = self.json(&format!(
                "/commits?sha={}&per_page=100&page={page}",
                encode_component(revision),
            ))?;

            let commits = document
                .as_array()
                .ok_or_else(|| invalid("GitHub commits response is not an array"))?;

            if commits.is_empty() {
                break;
            }

            for commit in commits {
                let sha = commit
                    .get("sha")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("GitHub commit has no SHA"))?;

                revisions.push(sha.to_owned());
            }

            if commits.len() < 100 {
                break;
            }

            page += 1;
        }

        Ok(revisions)
    }

    pub(crate) fn comparison(&self, base: &str, target: &str) -> Result<RemoteComparison> {
        let mut revisions = Vec::new();

        let mut page = 1usize;

        let mut base_revision = None;
        let target_revision = self.resolve_revision(target)?;
        let base = self.resolve_revision(base)?;

        loop {
            let document = self.json(&format!(
                "/compare/{}...{}?per_page=100&page={page}",
                encode_component(&base),
                encode_component(&target_revision),
            ))?;

            if page == 1 {
                let status = document
                    .get("status")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("GitHub comparison response has no status"))?;

                if !matches!(status, "ahead" | "identical") {
                    return Err(invalid(format!(
                        "Remote base is not an ancestor of target: comparison status is {status}",
                    ))
                    .into());
                }

                base_revision = Some(
                    document
                        .get("merge_base_commit")
                        .and_then(|value| value.get("sha"))
                        .and_then(Value::as_str)
                        .ok_or_else(|| invalid("GitHub comparison has no merge base SHA"))?
                        .to_owned(),
                );

                if base_revision.as_deref() != Some(base.as_str()) {
                    return Err(
                        invalid("GitHub comparison returned an unexpected merge base").into(),
                    );
                }
            }

            let commits = document
                .get("commits")
                .and_then(Value::as_array)
                .ok_or_else(|| invalid("GitHub comparison response has no commits"))?;

            for commit in commits {
                let sha = commit
                    .get("sha")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("GitHub comparison commit has no SHA"))?;

                revisions.push(sha.to_owned());
            }

            if commits.len() < 100 {
                break;
            }

            page += 1;
        }

        let base_revision =
            base_revision.ok_or_else(|| invalid("GitHub comparison did not resolve base"))?;

        // GitHub fournit les commits du plus ancien
        // au plus récent.
        revisions.reverse();

        // L'analyzer attend de rencontrer la base
        // pour arrêter son parcours.
        revisions.push(base_revision.clone());

        Ok(RemoteComparison::new(
            base_revision,
            target_revision,
            revisions,
        ))
    }

    pub(crate) fn show_file_at(&self, revision: &str, path: &Path) -> Result<Option<String>> {
        let path = format!(
            "/contents/{}?ref={}",
            encode_path(&path.to_string_lossy(),),
            encode_component(revision),
        );

        let (status, body) = self.request(&path, "application/vnd.github.raw+json")?;

        if status == 404 {
            return Ok(None);
        }

        ensure_http_success(status, &body)?;

        Ok(Some(body))
    }

    pub(crate) fn commit(&self, revision: &str) -> Result<Commit> {
        let first = self.commit_document(revision, 1, 100)?;

        let sha = first
            .get("sha")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("GitHub commit has no SHA"))?
            .to_owned();

        let parents = first
            .get("parents")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("GitHub commit has no parents"))?
            .iter()
            .filter_map(|parent| parent.get("sha").and_then(Value::as_str))
            .map(str::to_owned)
            .collect::<Vec<_>>();

        let message = first
            .get("commit")
            .and_then(|value| value.get("message"))
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("GitHub commit has no message"))?;

        let (subject, body) = split_message(message);

        let changes = if parents.len() > 1 {
            let merged = self.tree_entries(&sha)?;
            let trees = parents
                .iter()
                .map(|parent| self.tree_entries(parent))
                .collect::<Result<Vec<_>>>()?;
            let mut candidates: BTreeSet<_> = merged.keys().cloned().collect();

            for tree in &trees {
                candidates.extend(tree.keys().cloned());
            }

            candidates
                .into_iter()
                .filter(|path| trees.iter().all(|tree| tree.get(path) != merged.get(path)))
                .map(FileChange::Changed)
                .collect()
        } else {
            self.commit_changes(&sha, &first)?
        };

        Ok(Commit::new(sha, parents, subject, body, changes))
    }

    fn commit_changes(&self, revision: &str, first: &Value) -> Result<Vec<FileChange>> {
        let mut changes = Vec::new();

        let first_count = append_changes(first, &mut changes)?;

        if first_count < 100 {
            return Ok(changes);
        }

        let mut page = 2usize;

        loop {
            let document = self.commit_document(revision, page, 100)?;

            let count = append_changes(&document, &mut changes)?;

            if count < 100 {
                break;
            }

            page += 1;
        }

        Ok(changes)
    }

    fn commit_document(&self, revision: &str, page: usize, per_page: usize) -> Result<Value> {
        self.json(&format!(
            "/commits/{}?per_page={per_page}&page={page}",
            encode_component(revision),
        ))
    }

    fn json(&self, path: &str) -> Result<Value> {
        let (status, body) = self.request(path, "application/vnd.github+json")?;

        ensure_http_success(status, &body)?;

        Ok(serde_json::from_str(&body)?)
    }

    fn request(&self, path: &str, accept: &str) -> Result<(u16, String)> {
        let url = format!(
            "https://api.github.com/repos/{}/{}{}",
            self.owner, self.repository, path,
        );

        let token = env::var("GH_TOKEN")
            .ok()
            .or_else(|| env::var("GITHUB_TOKEN").ok());

        let mut command = Command::new("curl");

        command.args([
            "--silent",
            "--show-error",
            "--location",
            "--header",
            &format!("Accept: {accept}",),
            "--header",
            "X-GitHub-Api-Version: 2022-11-28",
            "--header",
            "User-Agent: release-manager",
            "--write-out",
            "\n%{http_code}",
        ]);

        if token.is_some() {
            command.args(["--header", "@-"]);
        }

        command
            .arg(url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = command
            .spawn()
            .map_err(|error| invalid(format!("Cannot execute curl: {error}",)))?;

        if let Some(token) = token {
            let mut stdin = child
                .stdin
                .take()
                .ok_or_else(|| invalid("Cannot open curl stdin"))?;

            writeln!(stdin, "Authorization: Bearer {token}",)?;
        } else {
            drop(child.stdin.take());
        }

        let output = child.wait_with_output()?;

        if !output.status.success() {
            return Err(invalid(format!(
                "GitHub API request failed: {}",
                String::from_utf8_lossy(&output.stderr,).trim(),
            ))
            .into());
        }

        let response = String::from_utf8(output.stdout)?;

        let (body, status) = response
            .rsplit_once('\n')
            .ok_or_else(|| invalid("GitHub response has no HTTP status"))?;

        let status = status
            .trim()
            .parse::<u16>()
            .map_err(|error| invalid(format!("Invalid GitHub HTTP status: {error}",)))?;

        Ok((status, body.to_owned()))
    }
}

pub(crate) fn identity(source: &str) -> Result<(String, String)> {
    let source = source
        .strip_prefix("https://")
        .or_else(|| source.strip_prefix("http://"))
        .unwrap_or(source);

    let source = source.strip_prefix("ssh://git@").unwrap_or(source);

    let source = source
        .strip_prefix("git@github.com:")
        .map(|path| format!("github.com/{path}",))
        .unwrap_or_else(|| source.to_owned());

    let source = source.split('@').next_back().unwrap_or(&source);

    let path = source
        .strip_prefix("github.com/")
        .ok_or_else(|| invalid(format!("Unsupported GitHub source: {source}",)))?;

    let path = path.trim_end_matches('/').trim_end_matches(".git");

    let (owner, repository) = path
        .split_once('/')
        .ok_or_else(|| invalid(format!("Invalid GitHub repository source: {source}",)))?;

    if owner.is_empty() || repository.is_empty() || repository.contains('/') {
        return Err(invalid(format!("Invalid GitHub repository source: {source}",)).into());
    }

    Ok((owner.to_ascii_lowercase(), repository.to_ascii_lowercase()))
}

fn append_changes(document: &Value, changes: &mut Vec<FileChange>) -> Result<usize> {
    let files = document
        .get("files")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("GitHub commit response has no files"))?;

    for file in files {
        let filename = file
            .get("filename")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("GitHub changed file has no filename"))?;

        if file.get("status").and_then(Value::as_str) == Some("renamed") {
            let previous = file
                .get("previous_filename")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("GitHub rename has no previous filename"))?;

            changes.push(FileChange::Renamed {
                old: PathBuf::from(previous),
                new: PathBuf::from(filename),
            });
        } else {
            changes.push(FileChange::Changed(PathBuf::from(filename)));
        }
    }

    Ok(files.len())
}

fn split_message(message: &str) -> (String, String) {
    match message.split_once('\n') {
        Some((subject, body)) => (subject.trim().to_owned(), body.trim().to_owned()),

        None => (message.trim().to_owned(), String::new()),
    }
}

fn ensure_http_success(status: u16, body: &str) -> Result<()> {
    if (200..300).contains(&status) {
        return Ok(());
    }

    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("message")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| body.trim().to_owned());

    Err(invalid(format!("GitHub API returned HTTP {status}: {message}",)).into())
}

fn normalize_revision(revision: &str) -> &str {
    revision
        .strip_prefix("refs/heads/")
        .or_else(|| revision.strip_prefix("refs/tags/"))
        .unwrap_or(revision)
}

fn encode_component(value: &str) -> String {
    encode(value, false)
}

fn encode_path(value: &str) -> String {
    encode(value, true)
}

fn encode(value: &str, preserve_slash: bool) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    let mut output = String::with_capacity(value.len());

    for byte in value.bytes() {
        let safe = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~')
            || (preserve_slash && byte == b'/');

        if safe {
            output.push(byte as char);
        } else {
            output.push('%');

            output.push(HEX[(byte >> 4) as usize] as char);

            output.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }

    output
}
