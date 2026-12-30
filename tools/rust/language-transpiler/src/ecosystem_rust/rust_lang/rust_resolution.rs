use std::path::PathBuf;

use crate::ecosystem_rust::RustDeclarationId;

/* What a path designates. `rest` names associated items of a declaration. */
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum RustResolution {
    Module {
        krate: PathBuf,
        module: Vec<String>,
    },
    Declaration {
        id: RustDeclarationId,
        rest: Vec<String>,
    },
    External(Vec<String>),
}
