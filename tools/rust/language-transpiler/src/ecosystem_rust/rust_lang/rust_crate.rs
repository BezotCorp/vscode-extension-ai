use std::{collections::BTreeMap, path::PathBuf};

use crate::ecosystem_rust::RustModule;

/* One loaded library and the names it gives its local dependencies. */
pub(crate) struct RustCrate<'a> {
    root: &'a RustModule,
    dependencies: BTreeMap<String, PathBuf>,
}

impl<'a> RustCrate<'a> {
    pub(crate) fn new(root: &'a RustModule, dependencies: BTreeMap<String, PathBuf>) -> Self {
        Self { root, dependencies }
    }

    pub(crate) fn root(&self) -> &'a RustModule {
        self.root
    }

    pub(crate) fn dependency(&self, alias: &str) -> Option<&PathBuf> {
        self.dependencies.get(alias)
    }

    pub(crate) fn dependencies(&self) -> impl Iterator<Item = (&String, &PathBuf)> {
        self.dependencies.iter()
    }

    pub(crate) fn module(&self, path: &[String]) -> Option<&'a RustModule> {
        path.iter().try_fold(self.root, |module, name| {
            module.child(name).map(|(_, child)| child)
        })
    }
}
