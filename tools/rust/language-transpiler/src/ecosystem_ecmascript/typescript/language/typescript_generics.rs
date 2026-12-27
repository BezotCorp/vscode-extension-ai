/* The <T, U> clause of a TypeScript declaration. */
pub(crate) struct TypeScriptGenerics<'a> {
    names: &'a [String],
}

impl<'a> TypeScriptGenerics<'a> {
    pub(crate) fn new(names: &'a [String]) -> Self {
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
