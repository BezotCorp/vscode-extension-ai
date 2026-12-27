use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Path, PathBuf},
};

use syn::Item;

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeChecker, TypeScriptValidator},
    generated_directory::GeneratedDirectory,
    language_mappings::RustTypeTranspiledIntoTs,
    transpilation::LinkedDependencies,
};

pub(crate) struct TranspiledPackage {
    directory: GeneratedDirectory,
    semantic_items: BTreeMap<PathBuf, Vec<Item>>,
    public_types: BTreeSet<String>,
    strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
}

impl TranspiledPackage {
    pub(crate) fn allows_generated_path(path: &Path) -> bool {
        path == Path::new("package.json")
            || path == Path::new("tsconfig.json")
            || (path.starts_with("src")
                && path.extension().is_some_and(|extension| extension == "ts"))
    }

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
        self.directory.generate(|directory, linked| {
            let validator = TypeScriptValidator::new(directory);

            if linked {
                validator.validate_project()
            } else {
                TypeChecker::for_environment(environment).check(&validator)
            }
        })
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
