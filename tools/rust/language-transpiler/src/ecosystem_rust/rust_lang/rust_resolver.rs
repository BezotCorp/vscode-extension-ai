use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Path, PathBuf},
};

use syn::{Item, Visibility};

use crate::ecosystem_rust::{
    RustCrate, RustDeclarationId, RustModule, RustResolution, RustSourceContext,
};

use crate::ecosystem_rust::rust_lang::{rust_exports::Exports, rust_lookups::Lookups};

/* Resolves the paths of loaded crates as their declaring modules see them. */
pub(crate) struct RustResolver<'a> {
    crates: BTreeMap<PathBuf, RustCrate<'a>>,
}

impl<'a> RustResolver<'a> {
    pub(crate) fn new(crates: BTreeMap<PathBuf, RustCrate<'a>>) -> Self {
        Self { crates }
    }

    pub(crate) fn krate(&self, krate: &Path) -> Result<&RustCrate<'a>, Box<dyn Error>> {
        self.crates.get(krate).ok_or_else(|| {
            format!("Rust project has not been analysed: {}", krate.display()).into()
        })
    }

    pub(crate) fn resolve(
        &self,
        krate: &Path,
        module: &[String],
        path: &[String],
        leading_colon: bool,
    ) -> Result<RustResolution, Box<dyn Error>> {
        self.resolve_path(krate, module, path, leading_colon, &mut BTreeSet::new())
    }

    /* Every type and function a crate declares, in module order. */
    pub(crate) fn declarations(
        &self,
        krate: &Path,
    ) -> Result<Vec<RustDeclarationId>, Box<dyn Error>> {
        let mut declarations = Vec::new();

        Self::collect_declarations(
            krate,
            self.krate(krate)?.root(),
            &mut Vec::new(),
            &mut declarations,
        );

        declarations
            .sort_by(|left, right| (left.module().len(), left).cmp(&(right.module().len(), right)));

        Ok(declarations)
    }

    fn collect_declarations(
        krate: &Path,
        module: &RustModule,
        path: &mut Vec<String>,
        output: &mut Vec<RustDeclarationId>,
    ) {
        for (name, _, function) in module.items().iter().filter_map(Self::declared) {
            output.push(RustDeclarationId::new(
                krate.to_path_buf(),
                path.clone(),
                name,
                function,
            ));
        }

        for (name, _, child) in module.named_children() {
            path.push(name.to_owned());
            Self::collect_declarations(krate, child, path, output);
            path.pop();
        }
    }

    fn declared(item: &Item) -> Option<(String, &Visibility, bool)> {
        match item {
            Item::Struct(item) => Some((item.ident.to_string(), &item.vis, false)),
            Item::Enum(item) => Some((item.ident.to_string(), &item.vis, false)),
            Item::Type(item) => Some((item.ident.to_string(), &item.vis, false)),
            Item::Trait(item) => Some((item.ident.to_string(), &item.vis, false)),
            Item::Fn(item) => Some((item.sig.ident.to_string(), &item.vis, true)),
            _ => None,
        }
    }

    pub(crate) fn is_enum(&self, id: &RustDeclarationId) -> bool {
        self.crates
            .get(id.krate())
            .and_then(|krate| krate.module(id.module()))
            .is_some_and(|module| {
                module
                    .items()
                    .iter()
                    .any(|item| matches!(item, Item::Enum(item) if item.ident == id.name()))
            })
    }

    fn resolve_path(
        &self,
        krate: &Path,
        module: &[String],
        path: &[String],
        leading_colon: bool,
        lookups: &mut Lookups,
    ) -> Result<RustResolution, Box<dyn Error>> {
        let external = || RustResolution::External(path.to_vec());

        let Some((head, rest)) = path.split_first() else {
            return Ok(external());
        };

        let dependency = |alias: &str| {
            self.crates
                .get(krate)
                .and_then(|krate| krate.dependency(alias))
                .map(|dependency| RustResolution::Module {
                    krate: dependency.clone(),
                    module: Vec::new(),
                })
        };

        let here = |module: &[String]| RustResolution::Module {
            krate: krate.to_path_buf(),
            module: module.to_vec(),
        };

        let mut current = if leading_colon {
            dependency(head).unwrap_or_else(external)
        } else {
            match head.as_str() {
                "crate" => here(&[]),
                "self" => here(module),
                "super" => here(module.split_last().map(|(_, parent)| parent).unwrap_or(&[])),
                _ => self
                    .lookup(krate, module, head, !rest.is_empty(), krate, lookups)?
                    .or_else(|| dependency(head))
                    .unwrap_or_else(external),
            }
        };

        if matches!(current, RustResolution::External(ref segments) if segments == path) {
            return Ok(current);
        }

        for (index, segment) in rest.iter().enumerate() {
            current = match current {
                RustResolution::Module {
                    krate: target,
                    module: mut inner,
                } => {
                    if segment == "super" {
                        inner.pop();

                        RustResolution::Module {
                            krate: target,
                            module: inner,
                        }
                    } else {
                        let more = index + 1 < rest.len();

                        match self.lookup(&target, &inner, segment, more, krate, lookups)? {
                            Some(found) => found,

                            None if target == krate => return Ok(external()),

                            None => {
                                return Err(format!(
                                    "{} is not exported by dependency {head}",
                                    path.join("::")
                                )
                                .into());
                            }
                        }
                    }
                }

                RustResolution::Declaration { id, mut rest } => {
                    rest.push(segment.clone());
                    RustResolution::Declaration { id, rest }
                }

                RustResolution::External(mut segments) => {
                    segments.push(segment.clone());
                    RustResolution::External(segments)
                }
            };
        }

        Ok(current)
    }

    /* `from` is the crate asking: others only see public names. */
    fn lookup(
        &self,
        krate: &Path,
        module: &[String],
        name: &str,
        prefer_module: bool,
        from: &Path,
        lookups: &mut Lookups,
    ) -> Result<Option<RustResolution>, Box<dyn Error>> {
        let key = (krate.to_path_buf(), module.to_vec(), name.to_owned());

        if !lookups.insert(key.clone()) {
            return Ok(None);
        }

        let found = self.find(krate, module, name, prefer_module, from, lookups);

        lookups.remove(&key);

        found
    }

    fn find(
        &self,
        krate: &Path,
        module: &[String],
        name: &str,
        prefer_module: bool,
        from: &Path,
        lookups: &mut Lookups,
    ) -> Result<Option<RustResolution>, Box<dyn Error>> {
        let Some(scope) = self.krate(krate)?.module(module) else {
            return Ok(None);
        };

        let outside = krate != from;

        let child = scope
            .child(name)
            .filter(|(public, _)| *public || !outside)
            .map(|_| {
                let mut inner = module.to_vec();
                inner.push(name.to_owned());

                RustResolution::Module {
                    krate: krate.to_path_buf(),
                    module: inner,
                }
            });

        if prefer_module && child.is_some() {
            return Ok(child);
        }

        let mut declarations =
            scope
                .items()
                .iter()
                .filter_map(Self::declared)
                .filter(|(declared, visibility, _)| {
                    declared == name && (!outside || matches!(visibility, Visibility::Public(_)))
                });

        if let Some((name, _, function)) = declarations.next() {
            if declarations.next().is_some() {
                return Err(format!("ambiguous Rust type and value namespace: {name}").into());
            }

            return Ok(Some(RustResolution::Declaration {
                id: RustDeclarationId::new(krate.to_path_buf(), module.to_vec(), name, function),
                rest: Vec::new(),
            }));
        }

        if child.is_some() {
            return Ok(child);
        }

        let context = RustSourceContext::from_items(scope.items());

        if let Some(target) = context.import(name)
            && (!outside || context.is_public(name))
        {
            /* `use name;` and `use name::name;` lead outside this scope. */
            let resolved = self.resolve_path(krate, module, target, false, lookups)?;

            return Ok(Some(resolved));
        }

        let mut candidates = BTreeSet::new();

        for (glob, public) in context.globs() {
            if outside && !public {
                continue;
            }

            let RustResolution::Module {
                krate: target,
                module: inner,
            } = self.resolve_path(krate, module, glob, false, lookups)?
            else {
                continue;
            };

            /* Private names are only visible below the module declaring them. */
            let viewer = if target == krate && module.starts_with(&inner) {
                target.clone()
            } else if target == krate && self.is_private(&target, &inner, name)? {
                continue;
            } else {
                krate.to_path_buf()
            };

            if let Some(found) = self.lookup(&target, &inner, name, false, &viewer, lookups)? {
                candidates.insert(found);
            }
        }

        if candidates.len() > 1 {
            return Err(format!("ambiguous glob import of {name}").into());
        }

        Ok(candidates.into_iter().next())
    }

    fn is_private(
        &self,
        krate: &Path,
        module: &[String],
        name: &str,
    ) -> Result<bool, Box<dyn Error>> {
        Ok(self.krate(krate)?.module(module).is_some_and(|module| {
            module
                .items()
                .iter()
                .filter_map(Self::declared)
                .any(|(declared, visibility, _)| {
                    declared == name && matches!(visibility, Visibility::Inherited)
                })
        }))
    }

    /* The types that code outside the crate can name, under each public name. */
    pub(crate) fn exports(&self, krate: &Path) -> Result<Exports, Box<dyn Error>> {
        let mut exports = Exports::new();

        self.collect_exports(krate, &mut Vec::new(), &mut BTreeSet::new(), &mut exports)?;

        Ok(exports)
    }

    fn collect_exports(
        &self,
        krate: &Path,
        module: &mut Vec<String>,
        visited: &mut BTreeSet<Vec<String>>,
        exports: &mut Exports,
    ) -> Result<(), Box<dyn Error>> {
        if !visited.insert(module.clone()) {
            return Ok(());
        }

        let Some(scope) = self.krate(krate)?.module(module) else {
            return Ok(());
        };

        for (name, visibility, function) in scope.items().iter().filter_map(Self::declared) {
            if !function && matches!(visibility, Visibility::Public(_)) {
                let id = RustDeclarationId::new(
                    krate.to_path_buf(),
                    module.clone(),
                    name.clone(),
                    false,
                );

                exports.entry(id).or_default().insert(name);
            }
        }

        let context = RustSourceContext::from_items(scope.items());

        for (alias, target) in context.public_imports() {
            let local = target.first().is_some_and(|first| {
                matches!(first.as_str(), "crate" | "self" | "super") || scope.child(first).is_some()
            });

            match self.resolve(krate, module, target, false)? {
                RustResolution::Declaration { id, rest } if id.krate() == krate => {
                    if !rest.is_empty() {
                        return Err("importing enum variants is not supported".into());
                    }

                    if !id.is_function() {
                        exports.entry(id).or_default().insert(alias.to_owned());
                    }
                }

                RustResolution::Module { .. } => {
                    return Err(format!("public module re-export is not supported: {alias}").into());
                }

                RustResolution::External(_) if local => {}

                _ => {
                    return Err("public re-exports of external items are not supported".into());
                }
            }
        }

        for (glob, public) in context.globs() {
            if !public {
                continue;
            }

            match self.resolve(krate, module, glob, false)? {
                RustResolution::Module {
                    krate: target,
                    module: mut inner,
                } if target == krate => {
                    self.collect_exports(krate, &mut inner, visited, exports)?;
                }

                _ => return Err("public re-exports of external items are not supported".into()),
            }
        }

        for (name, public, _) in scope.named_children() {
            if public {
                module.push(name.to_owned());
                self.collect_exports(krate, module, visited, exports)?;
                module.pop();
            }
        }

        Ok(())
    }
}
