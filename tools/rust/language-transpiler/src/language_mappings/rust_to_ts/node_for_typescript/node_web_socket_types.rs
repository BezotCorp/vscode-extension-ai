use crate::{ecosystem_ecmascript::JsEnvironment, language_mappings::MappedType};

/* The WebSocket types provided by the generated Node support file. */
pub(crate) struct NodeWebSocketTypes;

impl NodeWebSocketTypes {
    pub(crate) fn for_environment(environment: Option<JsEnvironment>) -> Option<Self> {
        (environment == Some(JsEnvironment::Node)).then_some(Self)
    }

    pub(crate) fn type_named(&self, rust_name: &str) -> Option<MappedType> {
        let name = match rust_name {
            "WebSocketStream" => "NodeWebSocketStream",
            "WebSocketConfig" => "NodeWebSocketConfig",
            "Bytes" => "Bytes",
            "Utf8Bytes" => "Utf8Bytes",
            _ => return None,
        };

        Some(MappedType::external("./node_runtime", name, name))
    }
}
