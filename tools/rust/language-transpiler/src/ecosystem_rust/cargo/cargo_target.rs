use std::path::{Path, PathBuf};

/* One library or executable target, with the file that roots its modules. */
#[derive(Clone)]
pub(crate) struct CargoTarget {
    name: String,
    root: PathBuf,
    binary: bool,
}

impl CargoTarget {
    pub(crate) fn new(name: String, root: PathBuf, binary: bool) -> Self {
        Self { name, root, binary }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn is_binary(&self) -> bool {
        self.binary
    }
}
