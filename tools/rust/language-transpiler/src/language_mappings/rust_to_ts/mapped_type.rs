use crate::{ecosystem_ecmascript::TypeScriptType, language_mappings::RustTypeTranspiledIntoTs};

/* A TypeScript type whose declarations are the ones this mapping writes. */
pub(crate) type MappedType = TypeScriptType<RustTypeTranspiledIntoTs>;
