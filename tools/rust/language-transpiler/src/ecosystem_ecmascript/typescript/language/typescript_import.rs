pub(crate) struct TypeScriptImport<'a> {
    module: &'a str,
    names: &'a str,
}

impl<'a> TypeScriptImport<'a> {
    pub(crate) fn new(module: &'a str, names: &'a str) -> Self {
        Self { module, names }
    }

    pub(crate) fn render(&self) -> String {
        format!("import {{ {} }} from {:?};", self.names, self.module,)
    }

    pub(crate) fn render_type(&self) -> String {
        format!("import type {{ {} }} from {:?};", self.names, self.module,)
    }
}
