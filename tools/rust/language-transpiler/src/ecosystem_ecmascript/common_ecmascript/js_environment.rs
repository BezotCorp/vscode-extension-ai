/*
 * Where the produced JavaScript runs. An unknown environment is
 * expressed with Option::None.
 */
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum JsEnvironment {
    Node,
    Bun,
    Deno,
    Browser,
}

impl JsEnvironment {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Bun => "bun",
            Self::Deno => "deno",
            Self::Browser => "browser",
        }
    }
}
