use std::path::PathBuf;

/* What makes a declaration unique, whatever it is called where it is used. */
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct RustDeclarationId {
    krate: PathBuf,
    module: Vec<String>,
    name: String,
    function: bool,
}

impl RustDeclarationId {
    pub(crate) fn new(krate: PathBuf, module: Vec<String>, name: String, function: bool) -> Self {
        Self {
            krate,
            module,
            name,
            function,
        }
    }

    pub(crate) fn krate(&self) -> &PathBuf {
        &self.krate
    }

    pub(crate) fn module(&self) -> &[String] {
        &self.module
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn is_function(&self) -> bool {
        self.function
    }
}
