use crate::{ecosystem_ecmascript::TypeScriptFile, language_mappings::RustTypeTranspiledIntoTs};

/* A TypeScript file whose declarations are the ones this mapping writes. */
pub(crate) type MappedFile = TypeScriptFile<RustTypeTranspiledIntoTs>;
