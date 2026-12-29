use syn::Item;

use crate::ecosystem_rust::{RustReachability, RustSyntax};

pub(crate) struct RustProgram {
    items: Vec<Item>,
    reachability: RustReachability,
}

impl RustProgram {
    pub(crate) fn from_syntax(syntax: RustSyntax) -> Self {
        let mut items = Vec::new();

        for file in syntax.into_files() {
            file.items.flatten_into(&mut items);
        }

        let reachability = RustReachability::analyse(&items);

        Self {
            items,
            reachability,
        }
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
