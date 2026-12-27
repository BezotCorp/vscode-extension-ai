use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::Item;

use crate::{
    ecosystem_ecmascript::JsEnvironment, generated_directory::GeneratedDirectory,
    language_mappings::RustTypeTranspiledIntoTs, linked_dependencies::LinkedDependencies,
};

pub(crate) struct TranspiledPackage {
    directory: GeneratedDirectory,
    semantic_items: BTreeMap<PathBuf, Vec<Item>>,
    public_types: BTreeSet<String>,
    strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
}

impl TranspiledPackage {
    pub(crate) fn new(
        directory: GeneratedDirectory,
        semantic_items: BTreeMap<PathBuf, Vec<Item>>,
        public_types: BTreeSet<String>,
        strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
    ) -> Self {
        Self {
            directory,
            semantic_items,
            public_types,
            strict_types,
        }
    }

    pub(crate) fn generate(
        &self,
        environment: Option<JsEnvironment>,
    ) -> Result<(), Box<dyn Error>> {
        self.directory.generate(environment)
    }

    pub(crate) fn check(&self) -> Result<(), Box<dyn Error>> {
        self.directory.check()
    }

    /* Hands over what a package depending on this one needs from it. */
    pub(crate) fn link_into(
        self,
        name: &str,
        dependencies: &mut LinkedDependencies,
    ) -> Result<(), Box<dyn Error>> {
        for symbol in self.public_types {
            dependencies.add_type_module(symbol, name)?;
        }

        for strict_type in self.strict_types {
            dependencies.add_strict_type(strict_type, name);
        }

        for (source, items) in self.semantic_items {
            dependencies.add_semantic_items(source, items);
        }

        dependencies.add_directory(self.directory);

        Ok(())
    }
}
