use std::collections::BTreeSet;

/* The <T, U> clause of a TypeScript declaration. */
pub(crate) struct TypeScriptGenerics<'a> {
    names: &'a BTreeSet<String>,
}

impl<'a> TypeScriptGenerics<'a> {
    pub(crate) fn new(names: &'a BTreeSet<String>) -> Self {
        Self { names }
    }

    pub(crate) fn render(&self) -> String {
        if self.names.is_empty() {
            return String::new();
        }

        let names = self.names.iter().map(String::as_str).collect::<Vec<_>>();

        format!("<{}>", names.join(", "))
    }
}
