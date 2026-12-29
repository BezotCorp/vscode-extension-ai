use std::{collections::BTreeSet, path::Path};

use crate::ecosystem_ecmascript::{TypeScriptFile, TypeScriptImport};

/* The index.ts of a generated package. */
pub(crate) struct IndexFile<'a, D> {
    files: &'a [TypeScriptFile<D>],
    value_exports: &'a BTreeSet<String>,
    executable: bool,
    re_exports: Vec<String>,
}

impl<'a, D> IndexFile<'a, D> {
    pub(crate) fn new(
        files: &'a [TypeScriptFile<D>],
        value_exports: &'a BTreeSet<String>,
        executable: bool,
    ) -> Self {
        Self {
            files,
            value_exports,
            executable,
            re_exports: Vec::new(),
        }
    }

    pub(crate) fn re_export_all(&mut self, module: &str) {
        let module = TypeScriptImport::module_specifier(module);

        self.re_exports.push(format!("export * from {module:?};"));
    }

    pub(crate) fn re_export_type(&mut self, name: &str, module: &str) {
        let module = TypeScriptImport::module_specifier(module);

        self.re_exports
            .push(format!("export type {{ {name} }} from {module:?};"));
    }

    pub(crate) fn render(&self) -> String {
        if self.executable {
            return "export {};\n".to_owned();
        }

        let mut lines = self
            .files
            .iter()
            .map(|file| self.export_of(file.type_name(), file.path()))
            .collect::<Vec<_>>();

        lines.extend(self.re_exports.iter().cloned());

        if lines.is_empty() {
            "export {};\n".to_owned()
        } else {
            format!("{}\n", lines.join("\n"),)
        }
    }

    fn export_of(&self, type_name: &str, path: &Path) -> String {
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .expect("generated TypeScript filename");

        if self.value_exports.contains(type_name) {
            format!("export {{ {type_name} }} from \"./{stem}.js\";")
        } else {
            format!("export type {{ {type_name} }} from \"./{stem}.js\";")
        }
    }
}
