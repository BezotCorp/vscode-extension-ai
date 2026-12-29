use std::{collections::BTreeMap, error::Error, path::PathBuf};

use syn::{Item, ItemFn, ReturnType};

use crate::{
    ecosystem_ecmascript::{TypeScriptFile, TypeScriptType},
    ecosystem_rust::SynTypeReading,
    language_mappings::RustTypeTranspiledIntoTs,
    transpilation::{TypeScriptExpressionEmitter, TypeScriptImports, TypeTranspiler},
};

pub(crate) trait ExecutableEntry {
    fn typescript_executable(
        &self,
        items: &[Item],
        modules: &BTreeMap<String, String>,
        type_transpiler: &TypeTranspiler<'_>,
    ) -> Result<TypeScriptFile<RustTypeTranspiledIntoTs>, Box<dyn Error>>;
}

impl ExecutableEntry for ItemFn {
    fn typescript_executable(
        &self,
        items: &[Item],
        modules: &BTreeMap<String, String>,
        type_transpiler: &TypeTranspiler<'_>,
    ) -> Result<TypeScriptFile<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        if !self.sig.inputs.is_empty() || self.sig.asyncness.is_some() {
            return Err("unsupported Rust executable entry signature".into());
        }

        let (return_type, execution) = match &self.sig.output {
            ReturnType::Default => ("void", "main();"),

            ReturnType::Type(_, ty) if syn::Type::type_name(ty).as_deref() == Some("ExitCode") => {
                ("number", "process.exitCode = main();")
            }

            _ => return Err("unsupported executable return type".into()),
        };

        let mut emitter =
            TypeScriptExpressionEmitter::new("main".to_owned(), items, &self.sig, type_transpiler);

        let body = emitter.block_with_tail(&self.block, 2, return_type != "void")?;

        let mut types = emitter
            .numeric_types()
            .iter()
            .copied()
            .map(RustTypeTranspiledIntoTs::typescript_type)
            .collect::<Vec<_>>();

        for name in modules.keys() {
            if body.contains(&format!("new {name}(")) || body.contains(&format!("{name}.")) {
                types.push(TypeScriptType::named(name, Vec::new()));
            }
        }

        let imports = TypeScriptImports::new("main", &types, true, &body, modules).render();

        let content = format!(
            "#!/usr/bin/env node\n{imports}\n\n\
             function main(): {return_type} {{\n{body}}}\n\n\
             {execution}\n"
        );

        let declarations = types
            .iter()
            .flat_map(|ty| ty.declarations().iter().copied())
            .collect();

        Ok(TypeScriptFile::new(
            "main",
            PathBuf::from("main.ts"),
            content,
            declarations,
        ))
    }
}
