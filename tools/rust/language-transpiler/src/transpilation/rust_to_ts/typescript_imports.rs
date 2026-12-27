use std::collections::{BTreeMap, BTreeSet};

use crate::{
    ecosystem_ecmascript::{TypeScriptImport, TypeScriptText, TypeScriptType},
    language_mappings::{
        RustResultTs, RustRuntimeTs, RustTypeTranspiledIntoTs, TypeScriptNodeRuntime,
    },
};

pub(crate) struct TypeScriptImports<'a> {
    owner: &'a str,
    types: &'a [TypeScriptType<RustTypeTranspiledIntoTs>],
    uses_rust_runtime: bool,
    body: &'a str,
    modules: &'a BTreeMap<String, String>,
}

impl<'a> TypeScriptImports<'a> {
    pub(crate) fn new(
        owner: &'a str,
        types: &'a [TypeScriptType<RustTypeTranspiledIntoTs>],
        uses_rust_runtime: bool,
        body: &'a str,
        modules: &'a BTreeMap<String, String>,
    ) -> Self {
        Self {
            owner,
            types,
            uses_rust_runtime,
            body,
            modules,
        }
    }

    pub(crate) fn render(&self) -> String {
        let mut lines = BTreeSet::new();

        let mut node_runtime_imports = BTreeSet::new();

        for helper in TypeScriptNodeRuntime::HELPERS {
            if self.body.contains(helper) {
                node_runtime_imports.insert((*helper).to_owned());
            }
        }

        let declarations = self
            .types
            .iter()
            .flat_map(|generated| generated.declarations())
            .map(|declaration| declaration.typescript_name().to_owned())
            .collect::<BTreeSet<_>>();

        if !declarations.is_empty() {
            lines.insert(
                TypeScriptImport::new(
                    "./rust_types",
                    &declarations.into_iter().collect::<Vec<_>>().join(", "),
                )
                .render_type(),
            );
        }

        let mut numeric_imports = BTreeSet::new();

        for name in [
            "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128",
        ] {
            if self.body.contains(&format!("{name}("))
                && let Some(numeric_type) = RustTypeTranspiledIntoTs::from_rust_ident(name)
                && self
                    .types
                    .iter()
                    .any(|ty| ty.declarations().contains(&numeric_type))
            {
                numeric_imports.insert(name);
            }
        }

        if !numeric_imports.is_empty() {
            lines.insert(
                TypeScriptImport::new(
                    "./rust_types",
                    &numeric_imports.into_iter().collect::<Vec<_>>().join(", "),
                )
                .render(),
            );
        }

        for generated in self.types {
            for (module, external) in generated.external_imports() {
                if module == TypeScriptNodeRuntime::MODULE {
                    node_runtime_imports.extend(external.iter().map(|name| {
                        if matches!(name.as_str(), "Bytes" | "Utf8Bytes") {
                            format!("type {name}")
                        } else {
                            name.clone()
                        }
                    }));

                    continue;
                }

                lines.insert(
                    TypeScriptImport::new(
                        module,
                        &external.iter().cloned().collect::<Vec<_>>().join(", "),
                    )
                    .render_type(),
                );
            }

            for named in generated.named_types() {
                if named == self.owner || matches!(named.as_str(), "Set" | "Map") {
                    continue;
                }

                if named == RustResultTs::NAME {
                    lines.insert(TypeScriptImport::new(RustRuntimeTs::MODULE, named).render_type());

                    continue;
                }

                /*
                 * A Rust type referenced from behavioral code may
                 * also be used as a runtime value:
                 *
                 * LocalServerConnection::new(...)
                 *
                 * A normal TypeScript import remains valid when
                 * the symbol is only used as a type.
                 */
                let module = self
                    .modules
                    .get(named)
                    .cloned()
                    .unwrap_or_else(|| format!("./{}", named.snake_case()));

                lines.insert(TypeScriptImport::new(&module, named).render());
            }
        }

        if !node_runtime_imports.is_empty() {
            lines.insert(
                TypeScriptImport::new(
                    TypeScriptNodeRuntime::MODULE,
                    &node_runtime_imports
                        .into_iter()
                        .collect::<Vec<_>>()
                        .join(", "),
                )
                .render(),
            );
        }

        if self.uses_rust_runtime {
            let imports = RustRuntimeTs::HELPERS
                .iter()
                .copied()
                .filter(|helper| {
                    self.body.contains(&format!("{helper}("))
                        || self.body.contains(&format!("{helper}<"))
                })
                .collect::<BTreeSet<_>>();

            if !imports.is_empty() {
                lines.insert(
                    TypeScriptImport::new(
                        RustRuntimeTs::MODULE,
                        &imports.into_iter().collect::<Vec<_>>().join(", "),
                    )
                    .render(),
                );
            }
        }

        lines.into_iter().collect::<Vec<_>>().join("\n")
    }
}
