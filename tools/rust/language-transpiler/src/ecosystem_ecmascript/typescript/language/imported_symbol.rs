/* Where a package symbol is imported from, and the name published there. */
#[derive(Clone)]
pub(crate) struct ImportedSymbol {
    module: String,
    exported: String,
}

impl ImportedSymbol {
    pub(crate) fn new(module: String, exported: String) -> Self {
        Self { module, exported }
    }

    pub(crate) fn module(&self) -> &str {
        &self.module
    }

    /* The import clause that binds the published name to a local one. */
    pub(crate) fn specifier(&self, local: &str) -> String {
        if self.exported == local {
            local.to_owned()
        } else {
            format!("{} as {local}", self.exported)
        }
    }
}
