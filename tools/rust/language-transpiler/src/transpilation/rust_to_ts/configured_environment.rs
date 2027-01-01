use serde::Deserialize;

use crate::ecosystem_ecmascript::JsEnvironment;

/* What "runtime" may say in the configuration file. */
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ConfiguredEnvironment {
    Node,
    Bun,
    Deno,
    Browser,
    Generic,
}

impl ConfiguredEnvironment {
    pub(crate) fn environment(self) -> Option<JsEnvironment> {
        match self {
            Self::Node => Some(JsEnvironment::Node),
            Self::Bun => Some(JsEnvironment::Bun),
            Self::Deno => Some(JsEnvironment::Deno),
            Self::Browser => Some(JsEnvironment::Browser),
            Self::Generic => None,
        }
    }
}
