use std::collections::BTreeSet;

use crate::{
    ecosystem_ecmascript::{IndexFile, TypeScriptFile},
    language_mappings::{
        RustResultTs, RustRuntimeTs, RustTypeTranspiledIntoTs, TypeScriptNodeRuntime,
    },
    projection::Projection,
};

/* The runtime support that the generated files of a package rely on. */
pub(crate) struct RuntimeRequirements {
    strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
    rust_runtime: bool,
    node_runtime: bool,
}

impl RuntimeRequirements {
    pub(crate) fn detect(
        files: &[TypeScriptFile<RustTypeTranspiledIntoTs>],
        behavior_uses_rust_runtime: bool,
    ) -> Self {
        let node_runtime = files
            .iter()
            .any(|file| Self::imports_from(file.content(), TypeScriptNodeRuntime::MODULE));

        let rust_runtime = behavior_uses_rust_runtime
            || node_runtime
            || files
                .iter()
                .any(|file| Self::imports_from(file.content(), RustRuntimeTs::MODULE));

        let mut strict_types = files
            .iter()
            .flat_map(|file| file.declarations().iter().copied())
            .collect::<BTreeSet<_>>();

        if node_runtime {
            // node_runtime.ts imports these canonical types.
            strict_types.insert(RustTypeTranspiledIntoTs::Duration);
            strict_types.insert(RustTypeTranspiledIntoTs::SocketAddr);
        }

        if rust_runtime {
            // rust_runtime.ts imports these canonical types.
            strict_types.insert(RustTypeTranspiledIntoTs::U8);
            strict_types.insert(RustTypeTranspiledIntoTs::Usize);
        }

        Self {
            strict_types,
            rust_runtime,
            node_runtime,
        }
    }

    /* A quoted literal is escaped, so only a real import matches. */
    fn imports_from(content: &str, module: &str) -> bool {
        content.contains(&format!("from \"{module}.js\""))
    }

    pub(crate) fn strict_types(&self) -> &BTreeSet<RustTypeTranspiledIntoTs> {
        &self.strict_types
    }

    pub(crate) fn into_strict_types(self) -> BTreeSet<RustTypeTranspiledIntoTs> {
        self.strict_types
    }

    pub(crate) fn runtime_projections(&self) -> Vec<Projection> {
        let mut projections = Vec::new();

        if self.rust_runtime {
            projections.push(Projection::new(
                RustRuntimeTs::PATH,
                RustRuntimeTs::content(),
            ));
        }

        if self.node_runtime {
            projections.push(Projection::new(
                TypeScriptNodeRuntime::PATH,
                TypeScriptNodeRuntime::content(),
            ));
        }

        projections
    }

    pub(crate) fn add_re_exports<D>(&self, index: &mut IndexFile<'_, D>) {
        if !self.strict_types.is_empty() {
            index.re_export_all("./rust_types");
        }

        if self.rust_runtime {
            index.re_export_type(RustResultTs::NAME, RustRuntimeTs::MODULE);
        }
    }
}
