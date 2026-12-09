use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::{FnArg, ImplItem, Item, ItemImpl, Pat, ReturnType, Type, Visibility};

use crate::{
    rust_program::RustProgram, rust_source_context::RustSourceContext,
    type_transpiler::TypeTranspiler, typescript_expression_emitter::TypeScriptExpressionEmitter,
    typescript_file::TypeScriptFile, typescript_runtime::TypeScriptRuntime,
    typescript_type::TypeScriptType,
};

pub(crate) struct BehaviorEmission {
    files: Vec<TypeScriptFile>,
    value_exports: BTreeSet<String>,
    uses_rust_runtime: bool,
}

impl BehaviorEmission {
    pub(crate) fn files(self) -> Vec<TypeScriptFile> {
        self.files
    }

    pub(crate) fn value_exports(&self) -> &BTreeSet<String> {
        &self.value_exports
    }

    pub(crate) fn uses_rust_runtime(&self) -> bool {
        self.uses_rust_runtime
    }
}

pub(crate) struct TypeScriptBehaviorEmitter {
    runtime: TypeScriptRuntime,
}

impl TypeScriptBehaviorEmitter {
    pub(crate) fn new(runtime: TypeScriptRuntime) -> Self {
        Self { runtime }
    }

    pub(crate) fn emit(&self, program: &RustProgram) -> Result<BehaviorEmission, Box<dyn Error>> {
        let context = RustSourceContext::from_items(program.items());

        for item in program.items() {
            let Item::Fn(function) = item else {
                continue;
            };

            let name = function.sig.ident.to_string();

            if program.reachability().contains_function(&name) {
                return Err(format!(

                    "reachable free Rust function {name} has not yet been emitted into the TypeScript module graph"

                )

                .into());
            }
        }

        let mut structures = BTreeMap::new();

        let mut implementations: BTreeMap<String, Vec<&ItemImpl>> = BTreeMap::new();

        for item in program.items() {
            match item {
                Item::Struct(structure) => {
                    structures.insert(structure.ident.to_string(), structure);
                }

                Item::Impl(implementation) if implementation.trait_.is_none() => {
                    let Some(owner) = Self::owner(implementation) else {
                        continue;
                    };

                    implementations
                        .entry(owner)
                        .or_default()
                        .push(implementation);
                }

                _ => {}
            }
        }

        let mut files = Vec::new();

        let mut value_exports = BTreeSet::new();

        let mut uses_rust_runtime = false;

        for (owner, impls) in implementations {
            let Some(structure) = structures.get(&owner) else {
                continue;
            };

            let methods = impls
                .iter()
                .flat_map(|implementation| implementation.items.iter())
                .filter_map(|item| {
                    let ImplItem::Fn(method) = item else {
                        return None;
                    };

                    program
                        .reachability()
                        .contains_method(&owner, &method.sig.ident.to_string())
                        .then_some(method)
                })
                .collect::<Vec<_>>();

            if methods.is_empty() {
                continue;
            }

            let mut types = Vec::<TypeScriptType>::new();

            let mut fields = Vec::new();

            for field in structure.fields.iter() {
                let Some(identifier) = &field.ident else {
                    return Err(
                        format!("reachable tuple struct {owner} is not supported yet").into(),
                    );
                };

                let generated =
                    TypeTranspiler::transpile(&field.ty, &BTreeSet::new(), &context, self.runtime)?;

                fields.push((
                    identifier.to_string(),
                    generated.clone(),
                    matches!(field.vis, Visibility::Public(_)),
                ));

                types.push(generated);
            }

            let mut generated_methods = String::new();

            for method in methods {
                let generated = self.method(&owner, method, &context, &mut types)?;

                if [
                    "rustTry(",
                    "rustMap(",
                    "rustMapErr(",
                    "rustUnwrap(",
                    "rustUnwrapOr(",
                    "rustLen(",
                    "rustToVec(",
                ]
                .iter()
                .any(|helper| generated.contains(helper))
                {
                    uses_rust_runtime = true;
                }

                generated_methods.push_str(&generated);

                generated_methods.push('\n');
            }

            let mut content = String::new();

            if types
                .iter()
                .any(|generated| generated.named_types().contains("RustResult"))
            {
                uses_rust_runtime = true;
            }

            let imports = Self::imports(&owner, &types, uses_rust_runtime, &generated_methods);

            if !imports.is_empty() {
                content.push_str(&imports);

                content.push('\n');
            }

            content.push_str(&format!("export class {owner} {{\n"));

            for (name, generated, public) in &fields {
                let visibility = if *public { "public" } else { "private" };

                content.push_str(&format!(
                    "  {visibility} {}: {};\n",
                    Self::identifier(name,),
                    generated.expression(),
                ));
            }

            if !fields.is_empty() {
                content.push('\n');

                content.push_str("  private constructor(values: {\n");

                for (name, generated, _) in &fields {
                    content.push_str(&format!(
                        "    {}: {};\n",
                        Self::identifier(name,),
                        generated.expression(),
                    ));
                }

                content.push_str("  }) {\n");

                for (name, _, _) in &fields {
                    let name = Self::identifier(name);

                    content.push_str(&format!("    this.{name} = values.{name};\n"));
                }

                content.push_str("  }\n\n");
            }

            content.push_str(&generated_methods);

            content.push_str("}\n");

            let strict_types = types
                .iter()
                .flat_map(|generated| generated.strict_types().iter().copied())
                .collect();

            files.push(TypeScriptFile::new(
                owner.clone(),
                PathBuf::from(format!("{}.ts", Self::snake_case(&owner,),)),
                content,
                strict_types,
            ));

            value_exports.insert(owner);
        }

        Ok(BehaviorEmission {
            files,
            value_exports,
            uses_rust_runtime,
        })
    }

    fn method(
        &self,
        owner: &str,
        method: &syn::ImplItemFn,
        context: &RustSourceContext,
        types: &mut Vec<TypeScriptType>,
    ) -> Result<String, Box<dyn Error>> {
        let has_receiver = method
            .sig
            .inputs
            .iter()
            .any(|input| matches!(input, FnArg::Receiver(_)));

        let mut parameters = Vec::new();

        for input in &method.sig.inputs {
            match input {
                FnArg::Receiver(_) => {}

                FnArg::Typed(argument) => {
                    let Pat::Ident(identifier) = argument.pat.as_ref() else {
                        return Err(format!(
                            "reachable method {owner}::{} has unsupported parameter pattern",
                            method.sig.ident,
                        )
                        .into());
                    };

                    let generated =
                        Self::transpile_signature_type(owner, &argument.ty, context, self.runtime)?;

                    parameters.push(format!(
                        "{}: {}",
                        Self::identifier(&identifier.ident.to_string(),),
                        generated.expression(),
                    ));

                    types.push(generated);
                }
            }
        }

        let return_type = match &method.sig.output {
            ReturnType::Default => "void".to_owned(),

            ReturnType::Type(_, rust_type) => {
                if matches!(
                    rust_type.as_ref(),
                    Type::Tuple(tuple)
                        if tuple.elems.is_empty()
                ) {
                    "void".to_owned()
                } else {
                    let generated =
                        Self::transpile_signature_type(owner, rust_type, context, self.runtime)?;

                    let result = generated.expression().to_owned();

                    types.push(generated);

                    result
                }
            }
        };

        let return_type = if method.sig.asyncness.is_some() {
            format!("Promise<{return_type}>")
        } else {
            return_type
        };

        let visibility = if matches!(method.vis, Visibility::Inherited) {
            "private"
        } else {
            "public"
        };

        let static_keyword = if has_receiver { "" } else { " static" };

        let async_keyword = if method.sig.asyncness.is_some() {
            " async"
        } else {
            ""
        };

        let mut emitter = TypeScriptExpressionEmitter::new(Some(owner.to_owned()));

        let body = emitter.block(&method.block, 4)?;

        Ok(format!(
            "  {visibility}{static_keyword}{async_keyword} {}({}): {return_type} {{\n{}  }}\n",
            Self::identifier(&method.sig.ident.to_string(),),
            parameters.join(", "),
            body,
        ))
    }

    fn transpile_signature_type(
        owner: &str,
        rust_type: &Type,
        context: &RustSourceContext,
        runtime: TypeScriptRuntime,
    ) -> Result<TypeScriptType, Box<dyn Error>> {
        let mut generated =
            TypeTranspiler::transpile(rust_type, &BTreeSet::new(), context, runtime)?;

        generated.replace_named_type("Self", owner);

        Ok(generated)
    }

    fn imports(
        owner: &str,
        types: &[TypeScriptType],
        uses_rust_runtime: bool,
        body: &str,
    ) -> String {
        let mut lines = BTreeSet::new();

        let mut node_runtime_imports = BTreeSet::new();

        for helper in [
            "acceptWebSocketWithConfig",
            "bytesFrom",
            "rustIpIsLoopback",
            "rustSocketAddrIp",
            "rustSocketAddrNew",
            "rustTimeout",
            "utf8BytesFrom",
            "NodeTcpListener",
            "NodeWebSocketConfig",
        ] {
            if body.contains(helper) {
                node_runtime_imports.insert(helper.to_owned());
            }
        }

        let strict_types = types
            .iter()
            .flat_map(|generated| generated.strict_types())
            .map(|strict_type| strict_type.typescript_name().to_owned())
            .collect::<BTreeSet<_>>();

        if !strict_types.is_empty() {
            lines.insert(format!(
                "import type {{ {} }} from \"./rust_types\";",
                strict_types.into_iter().collect::<Vec<_>>().join(", "),
            ));
        }

        for generated in types {
            for (module, external) in generated.external_imports() {
                if module == "./node_runtime" {
                    node_runtime_imports.extend(external.iter().map(|name| {
                        if matches!(name.as_str(), "Bytes" | "Utf8Bytes") {
                            format!("type {name}")
                        } else {
                            name.clone()
                        }
                    }));

                    continue;
                }

                lines.insert(format!(
                    "import type {{ {} }} from {:?};",
                    external.iter().cloned().collect::<Vec<_>>().join(", "),
                    module,
                ));
            }

            for named in generated.named_types() {
                if named == owner || named == "Set" {
                    continue;
                }

                if named == "RustResult" {
                    lines.insert("import type { RustResult } from \"./rust_runtime\";".to_owned());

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
                lines.insert(format!(
                    "import {{ {named} }} from \"./{}\";",
                    Self::snake_case(named,),
                ));
            }
        }

        if !node_runtime_imports.is_empty() {
            lines.insert(format!(
                "import {{ {} }} from \"./node_runtime\";",
                node_runtime_imports
                    .into_iter()
                    .collect::<Vec<_>>()
                    .join(", "),
            ));
        }

        if uses_rust_runtime {
            lines.insert(
                "import { rustLen, rustMap, rustMapErr, rustToVec, rustTry, rustUnwrap, rustUnwrapOr } from \"./rust_runtime\";"
                    .to_owned(),
            );
        }

        lines.into_iter().collect::<Vec<_>>().join("\n")
    }

    fn owner(implementation: &ItemImpl) -> Option<String> {
        let Type::Path(path) = implementation.self_ty.as_ref() else {
            return None;
        };

        path.path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
    }

    fn identifier(value: &str) -> String {
        let mut output = String::new();

        let mut uppercase = false;

        for character in value.chars() {
            if character == '_' {
                uppercase = true;
                continue;
            }

            if uppercase {
                output.extend(character.to_uppercase());

                uppercase = false;
            } else {
                output.push(character);
            }
        }

        output
    }

    fn snake_case(value: &str) -> String {
        let mut output = String::new();

        for (index, character) in value.chars().enumerate() {
            if character.is_uppercase() {
                if index != 0 {
                    output.push('_');
                }

                output.extend(character.to_lowercase());
            } else {
                output.push(character);
            }
        }

        output
    }
}
