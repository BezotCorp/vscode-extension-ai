use std::collections::BTreeMap;

use syn::{ItemUse, UseTree};

#[derive(Clone, Debug, Default)]
pub(crate) struct RustSourceContext {
    imports: BTreeMap<String, String>,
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

    pub(crate) fn resolve_type_path(&self, path: &syn::Path) -> String {
        let segments = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>();

        let Some(first) = segments.first() else {
            return String::new();
        };

        let Some(resolved_first) = self.imports.get(first) else {
            return segments.join("::");
        };

        if segments.len() == 1 {
            return resolved_first.clone();
        }

        format!("{}::{}", resolved_first, segments[1..].join("::"),)
    }

    fn collect_use(&mut self, item: &ItemUse) {
        self.collect_tree(String::new(), &item.tree);
    }

    fn collect_tree(&mut self, prefix: String, tree: &UseTree) {
        match tree {
            UseTree::Path(path) => {
                let prefix = if prefix.is_empty() {
                    path.ident.to_string()
                } else {
                    format!("{prefix}::{}", path.ident,)
                };

                self.collect_tree(prefix, &path.tree);
            }

            UseTree::Name(name) => {
                if name.ident == "self" && !prefix.is_empty() {
                    if let Some(alias) = prefix.rsplit("::").next() {
                        self.imports.insert(alias.to_owned(), prefix.clone());
                    }

                    return;
                }

                let full = if prefix.is_empty() {
                    name.ident.to_string()
                } else {
                    format!("{prefix}::{}", name.ident,)
                };

                self.imports.insert(name.ident.to_string(), full);
            }

            UseTree::Rename(rename) => {
                if rename.ident == "self" && !prefix.is_empty() {
                    self.imports.insert(rename.rename.to_string(), prefix);
                    return;
                }

                let full = if prefix.is_empty() {
                    rename.ident.to_string()
                } else {
                    format!("{prefix}::{}", rename.ident,)
                };

                self.imports.insert(rename.rename.to_string(), full);
            }

            UseTree::Group(group) => {
                for item in &group.items {
                    self.collect_tree(prefix.clone(), item);
                }
            }

            UseTree::Glob(_) => {}
        }
    }
}
