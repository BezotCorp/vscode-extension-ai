use std::{collections::BTreeSet, path::PathBuf};

pub(crate) type Lookups = BTreeSet<(PathBuf, Vec<String>, String)>;
