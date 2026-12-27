use crate::ecosystem_ecmascript::JsEnvironment;

/* Linked packages can currently only be generated for Node. */
pub(crate) struct PackageLinking;

impl PackageLinking {
    pub(crate) fn is_supported_by(environment: Option<JsEnvironment>) -> bool {
        environment == Some(JsEnvironment::Node)
    }
}
