use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use syn::Item;

use crate::{
    generated_directory::GeneratedDirectory, rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs,
};

pub(crate) struct TranspiledPackage {
    pub(crate) directory: GeneratedDirectory,
    pub(crate) semantic_items: BTreeMap<PathBuf, Vec<Item>>,
    pub(crate) public_types: BTreeSet<String>,
    pub(crate) strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
}
