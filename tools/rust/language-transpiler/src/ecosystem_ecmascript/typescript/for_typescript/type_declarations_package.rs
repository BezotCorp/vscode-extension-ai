use crate::ecosystem_ecmascript::JsEnvironment;

/* The @types package a TypeScript project has to install. */
#[derive(Clone, Copy)]
pub(crate) enum TypeDeclarationsPackage {
    Node,
    Bun,
}

impl TypeDeclarationsPackage {
    pub(crate) fn for_environment(environment: Option<JsEnvironment>) -> Option<Self> {
        match environment {
            Some(JsEnvironment::Node) => Some(Self::Node),
            Some(JsEnvironment::Bun) => Some(Self::Bun),
            Some(JsEnvironment::Deno | JsEnvironment::Browser) | None => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Node => "@types/node",
            Self::Bun => "@types/bun",
        }
    }

    pub(crate) fn version(self) -> &'static str {
        match self {
            Self::Node | Self::Bun => "*",
        }
    }
}
