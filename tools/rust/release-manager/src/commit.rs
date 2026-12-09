use crate::file_change::FileChange;

#[derive(Debug)]
pub(crate) struct Commit {
    pub(crate) sha: String,
    pub(crate) parents: Vec<String>,
    pub(crate) subject: String,
    pub(crate) body: String,
    pub(crate) changes: Vec<FileChange>,
}

impl Commit {
    pub(crate) fn parent(&self) -> Option<&str> {
        self.parents.first().map(String::as_str)
    }

    pub(crate) fn is_merge(&self) -> bool {
        self.parents.len() > 1
    }
}
