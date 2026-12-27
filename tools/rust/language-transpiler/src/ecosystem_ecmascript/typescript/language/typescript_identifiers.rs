use std::collections::{BTreeMap, BTreeSet};

use crate::ecosystem_ecmascript::TypeScriptText;

#[derive(Default)]
pub(crate) struct TypeScriptIdentifiers {
    bindings: BTreeMap<String, String>,
    used: BTreeSet<String>,
    next_index: usize,
}

impl TypeScriptIdentifiers {
    pub(crate) fn bindings(&self) -> BTreeMap<String, String> {
        self.bindings.clone()
    }

    pub(crate) fn restore_bindings(&mut self, bindings: BTreeMap<String, String>) {
        self.bindings = bindings;
    }

    pub(crate) fn binding(&self, name: &str) -> Option<&str> {
        self.bindings.get(name).map(String::as_str)
    }

    pub(crate) fn declare(&mut self, source: &str, name: &str, reserved_prefix: &str) -> String {
        let fallback = format!("{reserved_prefix}binding");

        let generated = if name.is_typescript_identifier()
            && !name.is_reserved_typescript_identifier()
            && !name.starts_with(reserved_prefix)
            && !self.used.contains(name)
        {
            name.to_owned()
        } else {
            let base = if name.is_typescript_identifier() && !name.starts_with(reserved_prefix) {
                name
            } else {
                fallback.as_str()
            };

            loop {
                self.next_index += 1;

                let candidate = format!("{base}_{}", self.next_index);

                if !candidate.is_reserved_typescript_identifier() && !self.used.contains(&candidate)
                {
                    break candidate;
                }
            }
        };

        self.used.insert(generated.clone());

        self.bindings.insert(source.to_owned(), generated.clone());

        generated
    }
}
