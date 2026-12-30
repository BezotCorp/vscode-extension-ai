use crate::ecosystem_ecmascript::JsEnvironment;

/* The "types" entry of a tsconfig.json. */
#[derive(Clone, Copy)]
pub(crate) enum CompilerTypes {
    NodeGlobals,
    NoGlobals,
}

impl CompilerTypes {
    pub(crate) fn for_environment(environment: Option<JsEnvironment>) -> Self {
        match environment {
            Some(JsEnvironment::Node | JsEnvironment::Bun) => Self::NodeGlobals,
            Some(JsEnvironment::Deno | JsEnvironment::Browser) | None => Self::NoGlobals,
        }
    }

    pub(crate) fn names(self) -> &'static [&'static str] {
        match self {
            Self::NodeGlobals => &["node"],
            Self::NoGlobals => &[],
        }
    }
}
