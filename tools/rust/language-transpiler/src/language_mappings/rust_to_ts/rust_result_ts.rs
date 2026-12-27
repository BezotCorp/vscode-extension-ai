use crate::ecosystem_ecmascript::TypeScriptType;

use crate::language_mappings::{RustRuntimeTs, RustTypeTranspiledIntoTs};

/* Rust Result<T, E>, declared by the Rust runtime support file. */
pub(crate) struct RustResultTs;

impl RustResultTs {
    pub(crate) const NAME: &'static str = "RustResult";

    pub(crate) fn of(
        ok: TypeScriptType<RustTypeTranspiledIntoTs>,
        error: TypeScriptType<RustTypeTranspiledIntoTs>,
    ) -> TypeScriptType<RustTypeTranspiledIntoTs> {
        TypeScriptType::<RustTypeTranspiledIntoTs>::external_named(
            RustRuntimeTs::MODULE,
            Self::NAME,
            vec![ok, error],
        )
    }
}
