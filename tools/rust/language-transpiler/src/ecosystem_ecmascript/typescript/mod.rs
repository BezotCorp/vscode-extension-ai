mod for_typescript;
mod language;
mod package;

pub(crate) use for_typescript::{
    CompilerTypes, ExecutableGeneration, NodeWebSocketDeclarations, NodeWebSocketTypes,
    SocketAddress, SocketReader, TcpListener, TcpTypes, TypeChecker, TypeDeclarationsPackage,
    TypeScriptValidator, WebSocketHandshake, WebSocketTransport,
};
pub(crate) use language::{
    IndexFile, TypeScriptFile, TypeScriptGenerics, TypeScriptIdentifiers, TypeScriptImport,
    TypeScriptText, TypeScriptType,
};
pub(crate) use package::{TypeScriptConfig, TypeScriptPackageJson};
