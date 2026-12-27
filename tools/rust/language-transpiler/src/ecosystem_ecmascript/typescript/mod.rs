mod for_typescript;
mod language;
mod package;

pub(crate) use for_typescript::{
    CompilerTypes, TypeChecker, TypeDeclarationsPackage, TypeScriptValidator,
};
pub(crate) use language::{
    IndexFile, TypeScriptFile, TypeScriptGenerics, TypeScriptText, TypeScriptType,
};
pub(crate) use package::{TypeScriptConfig, TypeScriptPackageJson};
