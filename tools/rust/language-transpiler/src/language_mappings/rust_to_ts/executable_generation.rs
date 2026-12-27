use crate::ecosystem_ecmascript::JsEnvironment;

/* Rust executables can currently only be generated for Node. */
pub(crate) struct ExecutableGeneration;

impl ExecutableGeneration {
    pub(crate) fn is_supported_by(environment: Option<JsEnvironment>) -> bool {
        environment == Some(JsEnvironment::Node)
    }
}
