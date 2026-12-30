use std::collections::{BTreeMap, BTreeSet};

use crate::ecosystem_rust::RustDeclarationId;

pub(crate) type Exports = BTreeMap<RustDeclarationId, BTreeSet<String>>;
