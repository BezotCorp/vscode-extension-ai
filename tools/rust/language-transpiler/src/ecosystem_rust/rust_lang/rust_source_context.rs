use std::collections::{BTreeMap, BTreeSet};

use syn::{ItemUse, UseTree, Visibility};

/* What the `use` declarations of one module bring into scope. */
#[derive(Default)]
pub(crate) struct RustSourceContext {
    imports: BTreeMap<String, Vec<String>>,
    public: BTreeSet<String>,
    globs: Vec<(Vec<String>, bool)>,
}

impl RustSourceContext {
    pub(crate) fn from_items(items: &[syn::Item]) -> Self {
        let mut context = Self::default();

        for item in items {
            if let syn::Item::Use(item_use) = item {
                context.collect_use(item_use);
            }
        }

        context
    }

    pub(crate) fn import(&self, alias: &str) -> Option<&[String]> {
        self.imports.get(alias).map(Vec::as_slice)
    }

    pub(crate) fn imports(&self) -> impl Iterator<Item = &[String]> {
        self.imports.values().map(Vec::as_slice)
    }

    pub(crate) fn is_public(&self, alias: &str) -> bool {
        self.public.contains(alias)
    }

    pub(crate) fn public_imports(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.imports
            .iter()
            .filter(|(alias, _)| self.public.contains(*alias))
            .map(|(alias, target)| (alias.as_str(), target.as_slice()))
    }

    /* Each glob with whether it re-exports what it imports. */
    pub(crate) fn globs(&self) -> &[(Vec<String>, bool)] {
        &self.globs
    }

    fn collect_use(&mut self, item: &ItemUse) {
        let public = matches!(item.vis, Visibility::Public(_));

        self.collect_tree(&[], &item.tree, public);
    }

    fn collect_tree(&mut self, prefix: &[String], tree: &UseTree, public: bool) {
        let extended = |name: String| {
            let mut path = prefix.to_vec();
            path.push(name);
            path
        };

        match tree {
            UseTree::Path(path) => {
                self.collect_tree(&extended(path.ident.to_string()), &path.tree, public);
            }

            UseTree::Name(name) => {
                if name.ident == "self" {
                    if let Some(alias) = prefix.last() {
                        self.add(alias.clone(), prefix.to_vec(), public);
                    }

                    return;
                }

                let alias = name.ident.to_string();
                self.add(alias.clone(), extended(alias), public);
            }

            UseTree::Rename(rename) => {
                let target = if rename.ident == "self" {
                    prefix.to_vec()
                } else {
                    extended(rename.ident.to_string())
                };

                self.add(rename.rename.to_string(), target, public);
            }

            UseTree::Group(group) => {
                for item in &group.items {
                    self.collect_tree(prefix, item, public);
                }
            }

            UseTree::Glob(_) => self.globs.push((prefix.to_vec(), public)),
        }
    }

    fn add(&mut self, alias: String, target: Vec<String>, public: bool) {
        /* `use crate_name;` only names what is already in scope. */
        if target.len() == 1 && target[0] == alias {
            return;
        }

        if public {
            self.public.insert(alias.clone());
        }

        self.imports.insert(alias, target);
    }
}
