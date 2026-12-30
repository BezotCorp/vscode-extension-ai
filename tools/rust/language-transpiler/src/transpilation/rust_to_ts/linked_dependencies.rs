use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
    rc::Rc,
};

use crate::{
    ecosystem_ecmascript::{ImportedSymbol, TypeScriptText},
    ecosystem_rust::RustDeclaration,
    generated_directory::GeneratedDirectory,
    language_mappings::RustTypeTranspiledIntoTs,
    projection::Projection,
    transpilation::TranspiledPackage,
};

/* What the package being transpiled gets from the packages it depends on. */
#[derive(Default)]
pub(crate) struct LinkedDependencies {
    packages: BTreeMap<String, String>,
    variants: BTreeMap<String, String>,
    versions: BTreeMap<String, String>,
    aliases: BTreeMap<String, String>,
    strict_types: BTreeMap<RustTypeTranspiledIntoTs, String>,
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

    /* Packages may export the same name: each one is known by its Rust alias. */
    pub(crate) fn add_alias(&mut self, alias: &str, package: &str) {
        self.aliases.insert(alias.to_owned(), package.to_owned());
    }

    /* The first package declaring a type stays its owner. */
    pub(crate) fn add_strict_type(&mut self, strict_type: RustTypeTranspiledIntoTs, package: &str) {
        self.strict_types
            .entry(strict_type)
            .or_insert_with(|| package.to_owned());
    }

    pub(crate) fn add_directory(&mut self, directory: Rc<GeneratedDirectory>) {
        self.directories.push(directory);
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

    /* The imported types the package names, with those it declares itself. */
    pub(crate) fn known_types(
        &self,
        declarations: &[RustDeclaration],
        references: &BTreeMap<String, (String, String)>,
    ) -> Result<BTreeMap<String, ImportedSymbol>, Box<dyn Error>> {
        let mut known_types = BTreeMap::new();

        for (symbol, (alias, exported)) in references {
            let package = self
                .aliases
                .get(alias)
                .ok_or_else(|| format!("dependency {alias} has no generated package"))?;

            known_types.insert(
                symbol.clone(),
                ImportedSymbol::new(package.clone(), exported.clone()),
            );
        }

        for declaration in declarations {
            let name = declaration.name();
            let module = format!("./{}", name.snake_case());

            known_types.insert(name.clone(), ImportedSymbol::new(module, name));
        }

        Ok(known_types)
    }

    /* The finished package keeps its dependencies' directories. */
    pub(crate) fn into_package(
        self,
        root: impl Into<PathBuf>,
        projections: Vec<Projection>,
        validation_projections: Vec<Projection>,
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
            strict_types,
        )
    }
}
