use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectConfiguration {
    source: PathBuf,
    output: PathBuf,
}

impl ProjectConfiguration {
    pub(crate) fn source(&self) -> &Path {
        &self.source
    }

    pub(crate) fn into_paths(self) -> (PathBuf, PathBuf) {
        (self.source, self.output)
    }
}
