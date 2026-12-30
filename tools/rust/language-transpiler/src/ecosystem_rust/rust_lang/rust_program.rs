use syn::Item;

use crate::ecosystem_rust::RustReachability;

pub(crate) struct RustProgram {
    items: Vec<Item>,
    reachability: RustReachability,
}

impl RustProgram {
    pub(crate) fn new(items: Vec<Item>) -> Self {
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
