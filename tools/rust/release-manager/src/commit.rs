use crate::file_change::FileChange;

#[derive(Debug)]
pub(crate) struct Commit {
    sha: String,
    parents: Vec<String>,
    subject: String,
    body: String,
    changes: Vec<FileChange>,
}

impl Commit {
    pub(crate) fn new(
        sha: String,
        parents: Vec<String>,
        subject: String,
        body: String,
        changes: Vec<FileChange>,
    ) -> Self {
        Self {
            sha,
            parents,
            subject,
            body,
            changes,
        }
    }

    pub(crate) fn sha(&self) -> &str {
        &self.sha
    }

    pub(crate) fn subject(&self) -> &str {
        &self.subject
    }

    pub(crate) fn body(&self) -> &str {
        &self.body
    }

    pub(crate) fn changes(&self) -> &[FileChange] {
        &self.changes
    }

    pub(crate) fn parent(&self) -> Option<&str> {
        self.parents.first().map(String::as_str)
    }

    pub(crate) fn is_merge(&self) -> bool {
        self.parents.len() > 1
    }
}
