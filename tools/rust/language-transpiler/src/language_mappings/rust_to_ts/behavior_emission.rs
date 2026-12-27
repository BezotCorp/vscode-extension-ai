use std::collections::BTreeSet;

use crate::language_mappings::MappedFile;

pub(crate) struct BehaviorEmission {
    files: Vec<MappedFile>,
    value_exports: BTreeSet<String>,
    uses_rust_runtime: bool,
}

impl BehaviorEmission {
    pub(crate) fn new(
        files: Vec<MappedFile>,
        value_exports: BTreeSet<String>,
        uses_rust_runtime: bool,
    ) -> Self {
        Self {
            files,
            value_exports,
            uses_rust_runtime,
        }
    }

    pub(crate) fn files(self) -> Vec<MappedFile> {
        self.files
    }

    pub(crate) fn value_exports(&self) -> &BTreeSet<String> {
        &self.value_exports
    }

    pub(crate) fn uses_rust_runtime(&self) -> bool {
        self.uses_rust_runtime
    }
}
