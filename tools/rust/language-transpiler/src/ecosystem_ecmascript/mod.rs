mod common_ecmascript;
mod javascript;
mod typescript;

pub(crate) use common_ecmascript::{
    JsEnvironment, JsEnvironmentDetector, PackageJson, PackageManifest,
};
pub(crate) use typescript::{
    CompilerTypes, IndexFile, TypeChecker, TypeDeclarationsPackage, TypeScriptConfig,
    TypeScriptFile, TypeScriptGenerics, TypeScriptPackageJson, TypeScriptText, TypeScriptType,
    TypeScriptValidator,
};
