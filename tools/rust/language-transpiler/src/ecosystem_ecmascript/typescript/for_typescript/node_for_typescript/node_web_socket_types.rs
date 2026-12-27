use crate::ecosystem_ecmascript::{JsEnvironment, TypeScriptType};

/* The WebSocket types provided by the generated Node support file. */
pub(crate) struct NodeWebSocketTypes;

impl NodeWebSocketTypes {
    pub(crate) fn for_environment(environment: Option<JsEnvironment>) -> Option<Self> {
        (environment == Some(JsEnvironment::Node)).then_some(Self)
    }

    pub(crate) fn type_named<D: Ord>(&self, name: &str) -> Option<TypeScriptType<D>> {
        match name {
            "NodeWebSocketStream" | "NodeWebSocketConfig" | "Bytes" | "Utf8Bytes" => {
                Some(TypeScriptType::external("./node_runtime", name, name))
            }
            _ => None,
        }
    }
}
