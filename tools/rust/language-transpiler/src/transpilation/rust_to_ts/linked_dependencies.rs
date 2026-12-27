use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::Item;

use crate::{
    generated_directory::GeneratedDirectory, language_mappings::RustTypeTranspiledIntoTs,
    projection::Projection, transpilation::TranspiledPackage,
};

/* What the package being transpiled gets from the packages it depends on. */
#[derive(Default)]
pub(crate) struct LinkedDependencies {
    packages: BTreeMap<String, String>,
    type_modules: BTreeMap<String, String>,
    strict_types: BTreeMap<RustTypeTranspiledIntoTs, String>,
    semantic_items: BTreeMap<PathBuf, Vec<Item>>,
    directories: Vec<GeneratedDirectory>,
}

impl LinkedDependencies {
    pub(crate) fn add_package(
        &mut self,
        name: &str,
        relative: String,
    ) -> Result<(), Box<dyn Error>> {
        if self.packages.insert(name.to_owned(), relative).is_some() {
            return Err(format!("duplicate generated package name: {name}").into());
        }

        Ok(())
    }

    pub(crate) fn add_type_module(
        &mut self,
        symbol: String,
        package: &str,
    ) -> Result<(), Box<dyn Error>> {
        if self
            .type_modules
            .insert(symbol.clone(), package.to_owned())
            .is_some()
        {
            return Err(format!("ambiguous imported Rust type: {symbol}").into());
        }

        Ok(())
    }

    /* The first package declaring a type stays its owner. */
    pub(crate) fn add_strict_type(&mut self, strict_type: RustTypeTranspiledIntoTs, package: &str) {
        self.strict_types
            .entry(strict_type)
            .or_insert_with(|| package.to_owned());
    }

    pub(crate) fn add_semantic_items(&mut self, source: PathBuf, items: Vec<Item>) {
        self.semantic_items.entry(source).or_insert(items);
    }

    pub(crate) fn add_directory(&mut self, directory: GeneratedDirectory) {
        self.directories.push(directory);
    }

    pub(crate) fn set_own_items(&mut self, source: PathBuf, items: Vec<Item>) {
        self.semantic_items.insert(source, items);
    }

    pub(crate) fn packages(&self) -> &BTreeMap<String, String> {
        &self.packages
    }

    pub(crate) fn type_modules(&self) -> &BTreeMap<String, String> {
        &self.type_modules
    }

    pub(crate) fn package_declaring(&self, strict_type: RustTypeTranspiledIntoTs) -> Option<&str> {
        self.strict_types.get(&strict_type).map(String::as_str)
    }

    pub(crate) fn all_items(&self) -> Vec<Item> {
        self.semantic_items
            .values()
            .flat_map(|items| items.iter().cloned())
            .collect()
    }

    /* The finished package keeps its dependencies' directories and items. */
    pub(crate) fn into_package(
        self,
        root: impl Into<PathBuf>,
        projections: Vec<Projection>,
        public_types: BTreeSet<String>,
        strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
    ) -> TranspiledPackage {
        TranspiledPackage::new(
            GeneratedDirectory::new(
                root,
                projections,
                self.directories,
                TranspiledPackage::allows_generated_path,
            ),
            self.semantic_items,
            public_types,
            strict_types,
        )
    }
}
