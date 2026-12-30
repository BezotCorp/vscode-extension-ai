use std::collections::{BTreeMap, BTreeSet};

use crate::ecosystem_ecmascript::TypeScriptText;

/*
 * The local names of one generated function. Source names are kept; only the
 * names the transpiler invents move out of their way.
 */
pub(crate) struct TypeScriptIdentifiers {
    bindings: BTreeMap<String, String>,
    used: BTreeSet<String>,
    globals: BTreeSet<String>,
    sources: BTreeSet<String>,
    next_index: usize,
}

impl TypeScriptIdentifiers {
    /* `globals` are names the generated code needs for itself. */
    pub(crate) fn new(globals: BTreeSet<String>, sources: BTreeSet<String>) -> Self {
        Self {
            bindings: BTreeMap::new(),
            used: BTreeSet::new(),
            globals,
            sources,
            next_index: 0,
        }
    }

    pub(crate) fn used(&self) -> &BTreeSet<String> {
        &self.used
    }

    pub(crate) fn bindings(&self) -> BTreeMap<String, String> {
        self.bindings.clone()
    }

    pub(crate) fn restore_bindings(&mut self, bindings: BTreeMap<String, String>) {
        self.bindings = bindings;
    }

    pub(crate) fn binding(&self, name: &str) -> Option<&str> {
        self.bindings.get(name).map(String::as_str)
    }

    pub(crate) fn declare(&mut self, source: &str, name: &str) -> String {
        let generated = if name.is_typescript_identifier() && self.is_free(name) {
            name.to_owned()
        } else {
            let base = if name.is_typescript_identifier() {
                name
            } else {
                "__rust_binding"
            };

            self.derived(base)
        };

        self.used.insert(generated.clone());

        self.bindings.insert(source.to_owned(), generated.clone());

        generated
    }

    pub(crate) fn temporary(&mut self, purpose: &str) -> String {
        let base = format!("__rust_{purpose}");

        let generated = if self.is_free(&base) && !self.sources.contains(&base) {
            base
        } else {
            self.derived(&base)
        };

        self.used.insert(generated.clone());

        generated
    }

    fn is_free(&self, name: &str) -> bool {
        !name.is_reserved_typescript_identifier()
            && !self.globals.contains(name)
            && !self.used.contains(name)
    }

    fn derived(&mut self, base: &str) -> String {
        loop {
            self.next_index += 1;

            let candidate = format!("{base}_{}", self.next_index);

            if self.is_free(&candidate) && !self.sources.contains(&candidate) {
                break candidate;
            }
        }
    }
}
