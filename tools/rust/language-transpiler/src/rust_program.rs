use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use syn::Item;

use crate::rust_reachability::RustReachability;

pub(crate) struct RustProgram {
    items: Vec<Item>,
    reachability: RustReachability,
}

impl RustProgram {
    pub(crate) fn parse(crate_root: &Path) -> Result<Self, Box<dyn Error>> {
        let source_root = crate_root.join("src");

        let mut paths = Vec::new();

        Self::collect(&source_root, &mut paths)?;

        paths.sort();

        let mut items = Vec::new();

        for path in paths {
            let source = fs::read_to_string(&path)?;

            let file = syn::parse_file(&source)
                .map_err(|error| format!("cannot parse {}: {error}", path.display(),))?;

            Self::flatten_items(file.items, &mut items);
        }

        let reachability = RustReachability::analyse(&items);

        Ok(Self {
            items,
            reachability,
        })
    }

    pub(crate) fn items(&self) -> &[Item] {
        &self.items
    }

    pub(crate) fn reachability(&self) -> &RustReachability {
        &self.reachability
    }

    fn collect(directory: &Path, paths: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();

            if entry.file_type()?.is_dir() {
                Self::collect(&path, paths)?;

                continue;
            }

            if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
                paths.push(path);
            }
        }

        Ok(())
    }

    fn flatten_items(source: Vec<Item>, output: &mut Vec<Item>) {
        for item in source {
            match item {
                Item::Mod(mut module) => {
                    if let Some((_, nested)) = module.content.take() {
                        Self::flatten_items(nested, output);
                    }

                    output.push(Item::Mod(module));
                }

                item => {
                    output.push(item);
                }
            }
        }
    }
}
