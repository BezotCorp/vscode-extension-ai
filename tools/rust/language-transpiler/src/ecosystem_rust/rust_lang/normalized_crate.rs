use std::collections::BTreeMap;

use syn::Item;

pub(crate) struct NormalizedCrate {
    items: Vec<Item>,
    referenced_dependencies: BTreeMap<String, String>,
}

impl NormalizedCrate {
    pub(crate) fn new(items: Vec<Item>, referenced_dependencies: BTreeMap<String, String>) -> Self {
        Self {
            items,
            referenced_dependencies,
        }
    }

    pub(crate) fn into_parts(self) -> (Vec<Item>, BTreeMap<String, String>) {
        (self.items, self.referenced_dependencies)
    }
}
