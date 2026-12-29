use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
    rc::Rc,
};

use syn::Item;

use crate::{
    ecosystem_ecmascript::TypeScriptText, ecosystem_rust::RustDeclaration,
    generated_directory::GeneratedDirectory, language_mappings::RustTypeTranspiledIntoTs,
    projection::Projection, transpilation::TranspiledPackage,
};

/* What the package being transpiled gets from the packages it depends on. */
#[derive(Default)]
pub(crate) struct LinkedDependencies {
    packages: BTreeMap<String, String>,
    variants: BTreeMap<String, String>,
    versions: BTreeMap<String, String>,
    type_modules: BTreeMap<String, String>,
    strict_types: BTreeMap<RustTypeTranspiledIntoTs, String>,
    semantic_items: BTreeMap<PathBuf, Vec<Item>>,
    directories: Vec<Rc<GeneratedDirectory>>,
}

impl LinkedDependencies {
    pub(crate) fn add_package(
        &mut self,
        name: &str,
        relative: String,
        version: String,
    ) -> Result<(), Box<dyn Error>> {
        if self.packages.insert(name.to_owned(), relative).is_some() {
            return Err(format!("duplicate generated package name: {name}").into());
        }

        self.versions.insert(name.to_owned(), version);

        Ok(())
    }

    pub(crate) fn select_variant(&mut self, package: &str, variant: &str) {
        self.variants.insert(package.to_owned(), variant.to_owned());
    }

    pub(crate) fn variants(&self) -> &BTreeMap<String, String> {
        &self.variants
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

    pub(crate) fn add_directory(&mut self, directory: Rc<GeneratedDirectory>) {
        self.directories.push(directory);
    }

    pub(crate) fn set_own_items(&mut self, source: PathBuf, items: Vec<Item>) {
        self.semantic_items.insert(source, items);
    }

    pub(crate) fn packages(&self) -> &BTreeMap<String, String> {
        &self.packages
    }

    pub(crate) fn versions(&self) -> &BTreeMap<String, String> {
        &self.versions
    }

    pub(crate) fn package_declaring(&self, strict_type: RustTypeTranspiledIntoTs) -> Option<&str> {
        self.strict_types.get(&strict_type).map(String::as_str)
    }

    /* The imported types together with those the package declares itself. */
    pub(crate) fn known_types(
        &self,
        declarations: &[RustDeclaration],
    ) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
        let mut known_types = self.type_modules.clone();
        let mut local_modules = BTreeSet::new();

        for declaration in declarations {
            let name = declaration.name();
            let stem = name.snake_case();

            if matches!(
                stem.as_str(),
                "index" | "rust_types" | "rust_runtime" | "node_runtime"
            ) {
                return Err(
                    format!("Rust type {name} conflicts with generated file {stem}.ts").into(),
                );
            }

            let module = format!("./{stem}");

            if !local_modules.insert(module.clone()) {
                return Err(format!("multiple public Rust types would generate {stem}.ts").into());
            }

            if known_types.insert(name.clone(), module).is_some() {
                return Err(format!("ambiguous local Rust type: {name}").into());
            }
        }

        Ok(known_types)
    }

    /* The items of the whole package graph, whose type names must be unique. */
    pub(crate) fn all_items(&self) -> Result<Vec<Item>, Box<dyn Error>> {
        let items: Vec<Item> = self
            .semantic_items
            .values()
            .flat_map(|items| items.iter().cloned())
            .collect();

        let mut declared_names = BTreeSet::new();

        for item in &items {
            let name = match item {
                Item::Struct(item) => item.ident.to_string(),
                Item::Enum(item) => item.ident.to_string(),
                Item::Type(item) => item.ident.to_string(),
                _ => continue,
            };

            if !declared_names.insert(name.clone()) {
                return Err(format!("ambiguous Rust type in package graph: {name}").into());
            }
        }

        Ok(items)
    }

    /* The finished package keeps its dependencies' directories and items. */
    pub(crate) fn into_package(
        self,
        root: impl Into<PathBuf>,
        projections: Vec<Projection>,
        validation_projections: Vec<Projection>,
        public_types: BTreeSet<String>,
        strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
    ) -> TranspiledPackage {
        TranspiledPackage::new(
            GeneratedDirectory::new(
                root,
                projections,
                validation_projections,
                self.directories,
                TranspiledPackage::allows_generated_path,
            ),
            self.semantic_items,
            public_types,
            strict_types,
        )
    }
}
