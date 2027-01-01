use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use crate::ecosystem_ecmascript::{TypeScriptFile, TypeScriptImport};

/* The index.ts of a generated package. */
pub(crate) struct IndexFile<'a, D> {
    files: &'a [TypeScriptFile<D>],
    value_exports: &'a BTreeSet<String>,
    executable: bool,
    exported: Option<&'a BTreeMap<String, BTreeSet<String>>>,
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
            exported: None,
            re_exports: Vec::new(),
        }
    }

    /* Only public types are re-exported, under each of their public names. */
    pub(crate) fn restrict_to(&mut self, exported: &'a BTreeMap<String, BTreeSet<String>>) {
        self.exported = Some(exported);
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

        let mut lines = Vec::new();

        for file in self.files {
            let symbol = file.type_name();

            match self.exported {
                Some(exported) => {
                    for name in exported.get(symbol).into_iter().flatten() {
                        lines.push(self.export_of(symbol, name, file.path()));
                    }
                }

                None => lines.push(self.export_of(symbol, symbol, file.path())),
            }
        }

        lines.extend(self.re_exports.iter().cloned());

        if lines.is_empty() {
            "export {};\n".to_owned()
        } else {
            format!("{}\n", lines.join("\n"),)
        }
    }

    fn export_of(&self, symbol: &str, name: &str, path: &Path) -> String {
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .expect("generated TypeScript filename");

        let clause = if symbol == name {
            symbol.to_owned()
        } else {
            format!("{symbol} as {name}")
        };

        if self.value_exports.contains(symbol) {
            format!("export {{ {clause} }} from \"./{stem}.js\";")
        } else {
            format!("export type {{ {clause} }} from \"./{stem}.js\";")
        }
    }
}
