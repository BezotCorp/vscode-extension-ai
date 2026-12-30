use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

pub(crate) struct TypeScriptFile<D> {
    type_name: String,
    path: PathBuf,
    content: String,
    declarations: BTreeSet<D>,
}

impl<D> TypeScriptFile<D> {
    pub(crate) fn new(
        type_name: impl Into<String>,
        path: impl Into<PathBuf>,
        content: impl Into<String>,
        declarations: BTreeSet<D>,
    ) -> Self {
        Self {
            type_name: type_name.into(),
            path: path.into(),
            content: content.into(),
            declarations,
        }
    }

    pub(crate) fn type_name(&self) -> &str {
        &self.type_name
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn content(&self) -> &str {
        &self.content
    }

    pub(crate) fn declarations(&self) -> &BTreeSet<D> {
        &self.declarations
    }
}
