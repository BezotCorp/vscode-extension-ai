use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use crate::rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs;

pub(crate) struct TypeScriptFile {
    type_name: String,
    path: PathBuf,
    content: String,
    strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
}

impl TypeScriptFile {
    pub(crate) fn new(
        type_name: impl Into<String>,
        path: impl Into<PathBuf>,
        content: impl Into<String>,
        strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
    ) -> Self {
        Self {
            type_name: type_name.into(),
            path: path.into(),
            content: content.into(),
            strict_types,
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

    pub(crate) fn strict_types(&self) -> &BTreeSet<RustTypeTranspiledIntoTs> {
        &self.strict_types
    }
}
