use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Path, PathBuf},
};

use crate::ecosystem_rust::{
    CargoPackage, RustCfg, RustCrate, RustDeclarationId, RustDependencyGraph, RustIdentifier,
    RustModule, RustProject, RustResolver, RustSymbols,
};

pub(crate) struct RustProjects {
    projects: BTreeMap<PathBuf, RustProject>,
    dependencies: BTreeSet<PathBuf>,
}

impl RustProjects {
    pub(crate) fn analyse<'a>(
        sources: impl IntoIterator<Item = &'a Path>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut pending = BTreeMap::new();
        let mut dependencies = BTreeSet::new();

        for source in sources {
            let source = source.canonicalize()?;

            if pending.contains_key(&source) {
                continue;
            }

            let inspected = (|| -> Result<_, Box<dyn Error>> {
                let package = CargoPackage::inspect(&source)?;
                let cfg = RustCfg::detect(&source)?;
                let module = RustModule::load(package.sole_target()?.root(), &cfg)?;

                Ok((package, module))
            })()
            .map_err(|error| {
                format!("cannot analyse Rust project {}: {error}", source.display(),)
            })?;

            dependencies.extend(inspected.0.dependencies().iter().cloned());

            pending.insert(source, inspected);
        }

        let mut crates = BTreeMap::new();

        for (source, (package, module)) in &pending {
            let aliases = package
                .dependencies()
                .iter()
                .filter_map(|dependency| {
                    let (library, _) = pending.get(dependency)?;
                    let library_name = library.library_name();
                    let alias = package.rename_of(dependency).or(library_name.as_deref())?;

                    Some((alias.to_owned(), dependency.clone()))
                })
                .collect();

            crates.insert(source.clone(), RustCrate::new(module, aliases));
        }

        let resolver = RustResolver::new(crates);
        let mut exports = BTreeMap::new();
        let mut closures = BTreeMap::new();

        for source in pending.keys() {
            let described = |error: Box<dyn Error>| {
                format!("cannot analyse Rust project {}: {error}", source.display())
            };

            exports.insert(
                source.clone(),
                Self::published_names(&resolver, source, pending[source].0.kind().has_binary())
                    .map_err(described)?,
            );

            closures.insert(source.clone(), Self::closure(&resolver, source)?);
        }

        let mut projects = BTreeMap::new();

        /* The resolver borrows the modules, so the packages are copied out. */
        for (source, (package, _)) in &pending {
            let project = RustProject::analyse(
                package.clone(),
                source,
                &resolver,
                &closures[source],
                &exports,
            )
            .map_err(|error| {
                format!("cannot analyse Rust project {}: {error}", source.display(),)
            })?;

            projects.insert(source.clone(), project);
        }

        Ok(Self {
            projects,
            dependencies,
        })
    }

    /*
     * The names a crate publishes its types under. A name that several
     * declarations claim is replaced by their distinct symbols.
     */
    fn published_names(
        resolver: &RustResolver<'_>,
        source: &Path,
        executable: bool,
    ) -> Result<BTreeMap<RustDeclarationId, BTreeSet<String>>, Box<dyn Error>> {
        let mut symbols = RustSymbols::new(executable);

        symbols.allocate(&resolver.declarations(source)?, None);

        let exports = resolver.exports(source)?;
        let mut claims = BTreeMap::<&str, usize>::new();

        for name in exports.values().flatten() {
            *claims.entry(str::source_name(name)).or_default() += 1;
        }

        let mut occupied = claims
            .iter()
            .filter(|(name, count)| **count == 1 && **name != "RustResult")
            .map(|(name, _)| (*name).to_owned())
            .collect::<BTreeSet<_>>();

        occupied.insert("RustResult".to_owned());

        let mut published = BTreeMap::new();

        for (id, names) in &exports {
            let mut assigned = BTreeSet::new();

            for name in names {
                let name = str::source_name(name);

                if claims[name] == 1 && name != "RustResult" {
                    assigned.insert(name.to_owned());
                    continue;
                }

                let base = symbols.symbol(id).ok_or("unnamed public declaration")?;
                let mut candidate = base.to_owned();
                let mut suffix = 2;

                while occupied.contains(&candidate) {
                    candidate = format!("{base}{suffix}");
                    suffix += 1;
                }

                occupied.insert(candidate.clone());
                assigned.insert(candidate);
            }

            published.insert(id.clone(), assigned);
        }

        Ok(published)
    }

    /* Every crate reachable from one, with the alias that first reaches it. */
    fn closure(
        resolver: &RustResolver<'_>,
        source: &Path,
    ) -> Result<BTreeMap<PathBuf, String>, Box<dyn Error>> {
        let mut reached = BTreeMap::new();
        let mut pending = vec![source.to_path_buf()];

        while let Some(current) = pending.pop() {
            for (alias, dependency) in resolver.krate(&current)?.dependencies() {
                if dependency != source && !reached.contains_key(dependency) {
                    reached.insert(dependency.clone(), alias.clone());
                    pending.push(dependency.clone());
                }
            }
        }

        Ok(reached)
    }

    pub(crate) fn project(&self, source: &Path) -> Result<&RustProject, Box<dyn Error>> {
        self.projects.get(source).ok_or_else(|| {
            format!("Rust project has not been analysed: {}", source.display(),).into()
        })
    }

    pub(crate) fn publish_as(
        &mut self,
        source: &Path,
        name: Option<&str>,
        publish: Option<bool>,
    ) -> Result<(), Box<dyn Error>> {
        self.projects
            .get_mut(source)
            .ok_or_else(|| format!("Rust project has not been analysed: {}", source.display()))?
            .publish_as(name, publish);

        Ok(())
    }

    pub(crate) fn dependency_graph(&self) -> Result<RustDependencyGraph, Box<dyn Error>> {
        let dependencies = self
            .projects
            .iter()
            .map(|(source, project)| {
                (
                    source.clone(),
                    project.package().dependencies().iter().cloned().collect(),
                )
            })
            .collect();

        RustDependencyGraph::new(dependencies)
    }

    pub(crate) fn is_dependency(&self, source: &Path) -> bool {
        self.dependencies.contains(source)
    }
}
