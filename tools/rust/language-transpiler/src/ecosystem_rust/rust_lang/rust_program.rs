use std::{error::Error, fs, path::Path};

use syn::Item;

use crate::ecosystem_rust::{RustReachability, RustSourceDirectory};

pub(crate) struct RustProgram {
    items: Vec<Item>,
    reachability: RustReachability,
}

impl RustProgram {
    pub(crate) fn parse(crate_root: &Path) -> Result<Self, Box<dyn Error>> {
        let source_root = crate_root.join("src");

        let paths = RustSourceDirectory::new(source_root).rust_files()?;

        let mut items = Vec::new();

        for path in paths {
            let source = fs::read_to_string(&path)?;

            let file = syn::parse_file(&source)
                .map_err(|error| format!("cannot parse {}: {error}", path.display(),))?;

            file.items.flatten_into(&mut items);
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
}

pub(crate) trait FlattenItems {
    fn flatten_into(self, output: &mut Vec<Item>);
}

impl FlattenItems for Vec<Item> {
    fn flatten_into(self, output: &mut Vec<Item>) {
        for item in self {
            match item {
                Item::Mod(mut module) => {
                    if let Some((_, nested)) = module.content.take() {
                        nested.flatten_into(output);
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
