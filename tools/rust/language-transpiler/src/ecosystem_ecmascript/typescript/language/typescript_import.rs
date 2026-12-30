pub(crate) struct TypeScriptImport<'a> {
    module: &'a str,
    names: &'a str,
}

impl<'a> TypeScriptImport<'a> {
    pub(crate) fn new(module: &'a str, names: &'a str) -> Self {
        Self { module, names }
    }

    pub(crate) fn module_specifier(module: &str) -> String {
        if (module.starts_with("./") || module.starts_with("../")) && !module.ends_with(".js") {
            format!("{module}.js")
        } else {
            module.to_owned()
        }
    }

    pub(crate) fn render(&self) -> String {
        format!(
            "import {{ {} }} from {:?};",
            self.names,
            Self::module_specifier(self.module),
        )
    }

    pub(crate) fn render_type(&self) -> String {
        format!(
            "import type {{ {} }} from {:?};",
            self.names,
            Self::module_specifier(self.module),
        )
    }
}
