use std::error::Error;

use crate::ecosystem_ecmascript::{JsEnvironment, TypeScriptValidator};

/* The tool that checks the generated TypeScript. */
#[derive(Clone, Copy)]
pub(crate) enum TypeChecker {
    Tsc,
    Deno,
}

impl TypeChecker {
    pub(crate) fn for_environment(environment: Option<JsEnvironment>) -> Self {
        match environment {
            Some(JsEnvironment::Deno) => Self::Deno,
            Some(JsEnvironment::Node | JsEnvironment::Bun | JsEnvironment::Browser) | None => {
                Self::Tsc
            }
        }
    }

    pub(crate) fn check(self, validator: &TypeScriptValidator) -> Result<(), Box<dyn Error>> {
        match self {
            Self::Tsc => validator.check_with_tsc(),
            Self::Deno => {
                validator.check_with_deno()?;
                validator.check_with_tsc()
            }
        }
    }
}
