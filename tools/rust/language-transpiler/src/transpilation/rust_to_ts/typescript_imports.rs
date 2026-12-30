use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
};

use crate::{
    ecosystem_ecmascript::{ImportedSymbol, TypeScriptImport, TypeScriptReference, TypeScriptType},
    language_mappings::{
        RustResultTs, RustRuntimeTs, RustTypeTranspiledIntoTs, TypeScriptNodeRuntime,
    },
};

/* The imports of one generated file and its body with their local names. */
pub(crate) struct TypeScriptImports<'a> {
    owner: &'a str,
    types: &'a [TypeScriptType<RustTypeTranspiledIntoTs>],
    modules: &'a BTreeMap<String, ImportedSymbol>,
    /* The names the source binds, which an import must not take. */
    taken: &'a BTreeSet<String>,
}

impl<'a> TypeScriptImports<'a> {
    const NUMERIC_CONSTRUCTORS: &'static [&'static str] = &[
        "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
        "f32",
    ];

    pub(crate) fn new(
        owner: &'a str,
        types: &'a [TypeScriptType<RustTypeTranspiledIntoTs>],
        modules: &'a BTreeMap<String, ImportedSymbol>,
        taken: &'a BTreeSet<String>,
    ) -> Self {
        Self {
            owner,
            types,
            modules,
            taken,
        }
    }

    /* Returns the import block, the body and whether it needs the Rust runtime. */
    pub(crate) fn render(&self, body: &str) -> Result<(String, String, bool), Box<dyn Error>> {
        let mut taken = self.taken.clone();
        taken.remove(self.owner);

        let mut reserved = self.modules.keys().cloned().collect::<BTreeSet<_>>();

        reserved.insert(self.owner.to_owned());

        let (body, used) = body.resolve_references(&taken, &reserved);

        let mut lines = BTreeSet::new();
        let mut node_runtime_imports = BTreeSet::new();
        let mut runtime_imports = BTreeSet::new();
        let mut numeric_imports = BTreeSet::new();
        let mut symbols = BTreeSet::new();
        let mut uses_rust_runtime = false;

        for (name, local) in &used {
            let clause = if name == local {
                name.clone()
            } else {
                format!("{name} as {local}")
            };

            if Self::NUMERIC_CONSTRUCTORS.contains(&name.as_str()) {
                numeric_imports.insert(clause);
            } else if RustRuntimeTs::HELPERS.contains(&name.as_str()) {
                runtime_imports.insert(clause);
            } else if TypeScriptNodeRuntime::HELPERS.contains(&name.as_str()) {
                node_runtime_imports.insert(clause);
            } else {
                symbols.insert((name.as_str(), local.as_str()));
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
                if matches!(named.as_str(), "Set" | "Map") {
                    continue;
                }

                if named == RustResultTs::NAME {
                    uses_rust_runtime = true;
                    lines.insert(TypeScriptImport::new(RustRuntimeTs::MODULE, named).render_type());

                    continue;
                }

                /* A type annotation keeps the declared name. */
                symbols.insert((named.as_str(), named.as_str()));
            }
        }

        /* A value import also serves a symbol used only as a type. */
        for (symbol, local) in symbols {
            if symbol == self.owner {
                continue;
            }

            let source = self.modules.get(symbol).ok_or_else(|| {
                format!(
                    "{} references {symbol}, which has no resolved declaration",
                    self.owner
                )
            })?;

            lines.insert(TypeScriptImport::new(source.module(), &source.specifier(local)).render());
        }

        uses_rust_runtime |= !runtime_imports.is_empty();

        for (module, imports) in [
            ("./rust_types", numeric_imports),
            (TypeScriptNodeRuntime::MODULE, node_runtime_imports),
            (RustRuntimeTs::MODULE, runtime_imports),
        ] {
            if !imports.is_empty() {
                lines.insert(
                    TypeScriptImport::new(
                        module,
                        &imports.into_iter().collect::<Vec<_>>().join(", "),
                    )
                    .render(),
                );
            }
        }

        Ok((
            lines.into_iter().collect::<Vec<_>>().join("\n"),
            body,
            uses_rust_runtime,
        ))
    }
}
