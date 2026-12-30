use std::collections::BTreeMap;

use syn::{Block, ImplItemFn, ItemFn};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum ReachableItem {
    Function(String),
    Method { owner: String, name: String },
}

impl ReachableItem {
    pub(crate) fn body<'a>(
        &self,
        functions: &BTreeMap<String, &'a ItemFn>,
        methods: &BTreeMap<String, Vec<(String, &'a ImplItemFn)>>,
    ) -> Option<&'a Block> {
        match self {
            Self::Function(name) => functions.get(name).map(|function| function.block.as_ref()),

            Self::Method { owner, name } => methods.get(name).and_then(|candidates| {
                candidates.iter().find_map(|(candidate_owner, method)| {
                    (candidate_owner == owner).then_some(&method.block)
                })
            }),
        }
    }
}
