use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Path, PathBuf},
    rc::Rc,
};

use syn::Item;

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeChecker, TypeScriptValidator},
    generated_directory::GeneratedDirectory,
    language_mappings::RustTypeTranspiledIntoTs,
    projection::Projection,
    transpilation::LinkedDependencies,
};

pub(crate) struct TranspiledPackage {
    directory: Rc<GeneratedDirectory>,
    distribution: bool,
    environments: Vec<Option<JsEnvironment>>,
    variants: Vec<(Option<JsEnvironment>, TranspiledPackage)>,
    semantic_items: BTreeMap<PathBuf, Vec<Item>>,
    public_types: BTreeSet<String>,
    strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
}

impl TranspiledPackage {
    pub(crate) fn allows_generated_path(path: &Path) -> bool {
        path == Path::new("package.json")
            || path == Path::new("tsconfig.json")
            || [
                "tsconfig.node.json",
                "tsconfig.deno.json",
                "tsconfig.bun.json",
                "tsconfig.browser.json",
                "tsconfig.generic.json",
            ]
            .iter()
            .any(|name| path == Path::new(name))
            || (path.starts_with("src")
                && path.extension().is_some_and(|extension| extension == "ts"))
            || (path.starts_with("dist")
                && path.extension().is_some_and(|extension| {
                    matches!(
                        extension.to_str(),
                        Some("js" | "ts" | "map" | "mjs" | "mts" | "cjs" | "cts")
                    )
                }))
    }

    pub(crate) fn new(
        directory: GeneratedDirectory,
        semantic_items: BTreeMap<PathBuf, Vec<Item>>,
        public_types: BTreeSet<String>,
        strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
    ) -> Self {
        Self {
            directory: Rc::new(directory),
            distribution: false,
            environments: Vec::new(),
            variants: Vec::new(),
            semantic_items,
            public_types,
            strict_types,
        }
    }

    pub(crate) fn with_distribution(
        mut self,
        environments: Vec<Option<JsEnvironment>>,
        variants: Vec<(Option<JsEnvironment>, TranspiledPackage)>,
    ) -> Self {
        self.variants = variants;
        self.distribution = true;
        self.environments = environments;
        self
    }

    pub(crate) fn directory(&self) -> &GeneratedDirectory {
        &self.directory
    }

    pub(crate) fn source_projections(&self, variant: &str) -> Vec<Projection> {
        self.directory
            .projections()
            .iter()
            .filter_map(|projection| {
                let relative = projection.relative_path().strip_prefix("src").ok()?;

                Some(projection.relocated(Path::new("src").join(variant).join(relative)))
            })
            .collect()
    }

    pub(crate) fn prepare(
        &self,
        environment: Option<JsEnvironment>,
    ) -> Result<Vec<Projection>, Box<dyn Error>> {
        self.directory
            .prepare(|directory, linked| self.validate(directory, linked, environment))
    }

    pub(crate) fn generate(&self, projections: Vec<Projection>) -> Result<(), Box<dyn Error>> {
        self.directory.write_prepared(projections)
    }

    pub(crate) fn validate_destination(&self) -> Result<(), Box<dyn Error>> {
        self.directory.validate_destination()
    }

    pub(crate) fn check(&self, environment: Option<JsEnvironment>) -> Result<(), Box<dyn Error>> {
        self.directory
            .check(|directory, linked| self.validate(directory, linked, environment))
    }

    fn validate(
        &self,
        directory: &Path,
        linked: bool,
        environment: Option<JsEnvironment>,
    ) -> Result<(), Box<dyn Error>> {
        let validator = TypeScriptValidator::new(directory);

        if self.distribution {
            if self.environments.contains(&Some(JsEnvironment::Deno)) {
                validator.check_deno_entry(Path::new("src/deno/index.ts"))?;
            }

            return validator.validate_project();
        }

        if linked {
            if environment == Some(JsEnvironment::Deno) {
                validator.check_with_deno()?;
            }

            return validator.validate_project();
        }

        TypeChecker::for_environment(environment).check(&validator)
    }

    /* Hands over what a package depending on this one needs from it. */
    pub(crate) fn link_into(
        &self,
        name: &str,
        environment: Option<JsEnvironment>,
        dependencies: &mut LinkedDependencies,
    ) -> Result<(), Box<dyn Error>> {
        let selected = if self.distribution {
            let (_, package) = self
                .variants
                .iter()
                .find(|(candidate, _)| *candidate == environment)
                .ok_or_else(|| format!("package {name} has no compatible runtime variant"))?;

            dependencies.select_variant(name, environment.map_or("generic", JsEnvironment::as_str));

            package
        } else {
            self
        };

        selected.link_metadata(name, dependencies)?;

        dependencies.add_directory(Rc::clone(&self.directory));

        Ok(())
    }

    fn link_metadata(
        &self,
        name: &str,
        dependencies: &mut LinkedDependencies,
    ) -> Result<(), Box<dyn Error>> {
        for symbol in &self.public_types {
            dependencies.add_type_module(symbol.clone(), name)?;
        }

        for strict_type in &self.strict_types {
            dependencies.add_strict_type(*strict_type, name);
        }

        for (source, items) in &self.semantic_items {
            dependencies.add_semantic_items(source.clone(), items.clone());
        }

        Ok(())
    }
}
