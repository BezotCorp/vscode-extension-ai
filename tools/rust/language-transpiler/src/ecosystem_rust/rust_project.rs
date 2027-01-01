use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Path, PathBuf},
};

use syn::Item;

use crate::ecosystem_rust::{
    CargoPackage, CrateParser, RustDeclaration, RustDeclarationId, RustPathNormalizer, RustProgram,
    RustResolver, RustSymbols,
};

pub(crate) struct RustProject {
    package: CargoPackage,
    declarations: Vec<RustDeclaration>,
    program: RustProgram,
    semantic_items: Vec<Item>,
    exports: BTreeMap<String, BTreeSet<String>>,
    references: BTreeMap<String, (String, String)>,
    aliases: BTreeMap<PathBuf, String>,
}

impl RustProject {
    /*
     * `dependencies` lists every local crate this one reaches with the alias it
     * is known by, and `exports` the names each crate publishes its types under.
     */
    pub(crate) fn analyse(
        package: CargoPackage,
        source: &Path,
        resolver: &RustResolver<'_>,
        dependencies: &BTreeMap<PathBuf, String>,
        exports: &BTreeMap<PathBuf, BTreeMap<RustDeclarationId, BTreeSet<String>>>,
    ) -> Result<Self, Box<dyn Error>> {
        let executable = package.kind().has_binary();
        let mut symbols = RustSymbols::new(executable);

        symbols.allocate(&resolver.declarations(source)?, None);

        for (dependency, alias) in dependencies {
            symbols.allocate(&resolver.declarations(dependency)?, Some(alias));
        }

        let (items, referenced_dependencies) = RustPathNormalizer::new(resolver, &symbols, source)
            .normalize()?
            .into_parts();

        let mut semantic_items = items.clone();

        for dependency in dependencies.keys() {
            let (dependency_items, _) = RustPathNormalizer::new(resolver, &symbols, dependency)
                .normalize()?
                .into_parts();

            semantic_items.extend(dependency_items);
        }

        let aliases = resolver
            .krate(source)?
            .dependencies()
            .map(|(alias, path)| (path.clone(), alias.clone()))
            .collect::<BTreeMap<_, _>>();

        let mut references = BTreeMap::new();

        for (symbol, alias) in referenced_dependencies {
            let id = symbols
                .declaration(&symbol)
                .ok_or("unnamed dependency declaration")?;

            let names = exports
                .get(id.krate())
                .and_then(|exports| exports.get(id))
                .ok_or_else(|| format!("{} is not exported by dependency {alias}", id.name()))?;

            let exported = names
                .get(id.name())
                .or_else(|| names.first())
                .ok_or("exported declaration has no name")?;

            references.insert(symbol, (alias, exported.clone()));
        }

        Ok(Self {
            declarations: CrateParser::new(executable).parse(&items),
            exports: exports
                .get(source)
                .into_iter()
                .flatten()
                .filter_map(|(id, names)| Some((symbols.symbol(id)?.to_owned(), names.clone())))
                .collect(),
            package,
            program: RustProgram::new(items),
            semantic_items,
            references,
            aliases,
        })
    }

    pub(crate) fn publish_as(&mut self, name: Option<&str>, publish: Option<bool>) {
        self.package.publish_as(name, publish);
    }

    pub(crate) fn package(&self) -> &CargoPackage {
        &self.package
    }

    pub(crate) fn declarations(&self) -> &[RustDeclaration] {
        &self.declarations
    }

    pub(crate) fn program(&self) -> &RustProgram {
        &self.program
    }

    /* The package's items, then those of the crates it depends on. */
    pub(crate) fn semantic_items(&self) -> &[Item] {
        &self.semantic_items
    }

    pub(crate) fn exports(&self) -> &BTreeMap<String, BTreeSet<String>> {
        &self.exports
    }

    /* The dependency types this crate names: alias and exported name. */
    pub(crate) fn references(&self) -> &BTreeMap<String, (String, String)> {
        &self.references
    }

    pub(crate) fn alias_of(&self, dependency: &PathBuf) -> Option<&str> {
        self.aliases.get(dependency).map(String::as_str)
    }
}
