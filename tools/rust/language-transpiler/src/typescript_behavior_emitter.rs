use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::{FnArg, ImplItem, Item, ItemImpl, Pat, ReturnType, Type, Visibility};

use crate::{
    behavior_emission::BehaviorEmission, rust_expression_types::RustExpressionTypes,
    rust_program::RustProgram, rust_source_context::RustSourceContext,
    rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs, type_transpiler::TypeTranspiler,
    typescript_expression_emitter::TypeScriptExpressionEmitter, typescript_file::TypeScriptFile,
    typescript_identifiers::TypeScriptIdentifiers, typescript_runtime::TypeScriptRuntime,
    typescript_type::TypeScriptType,
};

pub(crate) struct TypeScriptBehaviorEmitter {
    runtime: TypeScriptRuntime,
}

impl TypeScriptBehaviorEmitter {
    pub(crate) fn new(runtime: TypeScriptRuntime) -> Self {
        Self { runtime }
    }

    pub(crate) fn emit(
        &self,
        program: &RustProgram,
        semantic_items: &[Item],
        modules: &BTreeMap<String, String>,
        executable: bool,
    ) -> Result<BehaviorEmission, Box<dyn Error>> {
        let context = RustSourceContext::from_items(program.items());

        for item in program.items() {
            let Item::Fn(function) = item else {
                continue;
            };

            let name = function.sig.ident.to_string();

            if executable && name == "main" {
                continue;
            }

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
            let mut owner_uses_rust_runtime = false;

            for method in methods {
                let generated =
                    self.method(&owner, method, &context, semantic_items, &mut types)?;

                if [
                    "rustTry(",
                    "RustResultBoundary",
                    "RustOptionBoundary",
                    "rustIter(",
                    "rustCheckedInteger(",
                    "rustMapGet(",
                    "rustMapInsert(",
                    "rustBTreeEntries(",
                    "rustSkip(",
                    "rustSplitOnce(",
                    "rustParseInteger(",
                    "rustAndThen(",
                    "rustIndex(",
                    "rustFind(",
                    "rustFilter(",
                    "rustCollect(",
                    "rustOkOr(",
                    "rustOptionMap(",
                    "rustOptionUnwrap(",
                    "rustOptionUnwrapOr(",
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
                    owner_uses_rust_runtime = true;
                }

                generated_methods.push_str(&generated);

                generated_methods.push('\n');
            }

            if Self::derives_default(structure)? {
                generated_methods.push_str(&Self::default_method(&owner, structure)?);
            }

            let mut content = String::new();

            if types
                .iter()
                .any(|generated| generated.named_types().contains("RustResult"))
            {
                owner_uses_rust_runtime = true;
            }

            uses_rust_runtime |= owner_uses_rust_runtime;

            let imports = Self::imports(
                &owner,
                &types,
                owner_uses_rust_runtime,
                &generated_methods,
                modules,
            );

            if !imports.is_empty() {
                content.push_str(&imports);

                content.push('\n');
            }

            content.push_str(&format!("export class {owner} {{\n"));

            for (name, generated, public) in &fields {
                let visibility = if *public { "public" } else { "private" };

                let name = TypeScriptIdentifiers::field_name(semantic_items, &owner, name);

                content.push_str(&format!(
                    "  {visibility} {name}: {};\n",
                    generated.expression(),
                ));
            }

            if !fields.is_empty() {
                content.push('\n');

                let visibility = if fields.iter().all(|(_, _, public)| *public) {
                    "public"
                } else {
                    "private"
                };

                content.push_str(&format!("  {visibility} constructor(values: {{\n"));

                for (name, generated, _) in &fields {
                    let name = TypeScriptIdentifiers::source_name(name);

                    content.push_str(&format!("    {name}: {};\n", generated.expression()));
                }

                content.push_str("  }) {\n");

                for (name, _, _) in &fields {
                    let field = TypeScriptIdentifiers::field_name(semantic_items, &owner, name);

                    let name = TypeScriptIdentifiers::source_name(name);

                    content.push_str(&format!("    this.{field} = values.{name};\n"));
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

        if executable {
            let main = program
                .items()
                .iter()
                .find_map(|item| {
                    let Item::Fn(function) = item else {
                        return None;
                    };

                    (function.sig.ident == "main").then_some(function)
                })
                .ok_or("executable has no main function")?;

            files.push(self.executable(main, semantic_items, modules)?);

            uses_rust_runtime = true;
        }

        Ok(BehaviorEmission::new(
            files,
            value_exports,
            uses_rust_runtime,
        ))
    }

    fn derives_default(structure: &syn::ItemStruct) -> Result<bool, Box<dyn Error>> {
        for attribute in &structure.attrs {
            if attribute.path().is_ident("derive") {
                let derivatives = attribute.parse_args_with(
                    syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
                )?;

                if derivatives.iter().any(|path| path.is_ident("Default")) {
                    return Ok(true);
                }
            }
        }

        Ok(false)
    }

    fn default_method(owner: &str, structure: &syn::ItemStruct) -> Result<String, Box<dyn Error>> {
        let mut fields = Vec::new();

        for field in &structure.fields {
            let name = field
                .ident
                .as_ref()
                .ok_or("Default for tuple structures is not supported yet")?;

            let ty = RustExpressionTypes::type_name(&field.ty)
                .ok_or("cannot resolve Default field type")?;

            let value = match ty.as_str() {
                "Vec" => "[]".to_owned(),

                "BTreeMap" | "HashMap" => "new Map()".to_owned(),

                "String" => "\"\"".to_owned(),

                "bool" => "false".to_owned(),

                "Option" => "null".to_owned(),

                "f64" => "0".to_owned(),

                name if RustExpressionTypes::integer(name) => {
                    if RustExpressionTypes::bigint(name) {
                        format!("{name}(0n)")
                    } else {
                        format!("{name}(0)")
                    }
                }

                _ => {
                    return Err(format!(
                        "unsupported derived Default field: {owner}::{name}: {ty}"
                    )
                    .into());
                }
            };

            fields.push(format!("{name}: {value}"));
        }

        let constructor = if fields.is_empty() {
            format!("new {owner}()")
        } else {
            format!("new {owner}({{ {} }})", fields.join(", "))
        };

        Ok(format!(
            "  public static default(): {owner} {{\n    return {constructor};\n  }}\n\n"
        ))
    }

    fn executable(
        &self,
        main: &syn::ItemFn,
        items: &[Item],
        modules: &BTreeMap<String, String>,
    ) -> Result<TypeScriptFile, Box<dyn Error>> {
        if !main.sig.inputs.is_empty() || main.sig.asyncness.is_some() {
            return Err("unsupported Rust executable entry signature".into());
        }

        let (return_type, execution) = match &main.sig.output {
            ReturnType::Default => ("void", "main();"),

            ReturnType::Type(_, ty)
                if RustExpressionTypes::type_name(ty).as_deref() == Some("ExitCode") =>
            {
                ("number", "process.exitCode = main();")
            }

            _ => return Err("unsupported executable return type".into()),
        };

        let mut emitter = TypeScriptExpressionEmitter::new("main".to_owned(), items, &main.sig);

        let body = emitter.block(&main.block, 2)?;

        let mut types = emitter
            .numeric_types()
            .iter()
            .copied()
            .map(TypeScriptType::strict)
            .collect::<Vec<_>>();

        for name in modules.keys() {
            if body.contains(&format!("new {name}(")) || body.contains(&format!("{name}.")) {
                types.push(TypeScriptType::named(name, Vec::new()));
            }
        }

        let imports = Self::imports("main", &types, true, &body, modules);

        let content = format!(
            "#!/usr/bin/env node\n{imports}\n\n\
             function main(): {return_type} {{\n{body}}}\n\n\
             {execution}\n"
        );

        let strict_types = types
            .iter()
            .flat_map(|ty| ty.strict_types().iter().copied())
            .collect();

        Ok(TypeScriptFile::new(
            "main",
            PathBuf::from("main.ts"),
            content,
            strict_types,
        ))
    }

    fn method(
        &self,
        owner: &str,
        method: &syn::ImplItemFn,
        context: &RustSourceContext,
        items: &[Item],
        types: &mut Vec<TypeScriptType>,
    ) -> Result<String, Box<dyn Error>> {
        let has_receiver = method
            .sig
            .inputs
            .iter()
            .any(|input| matches!(input, FnArg::Receiver(_)));

        let mut emitter = TypeScriptExpressionEmitter::new(owner.to_owned(), items, &method.sig);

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

                    let name = emitter.parameter_name(&identifier.ident.to_string());

                    parameters.push(format!("{name}: {}", generated.expression(),));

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

        let mut body = emitter.block(&method.block, 4)?;

        types.extend(
            emitter
                .numeric_types()
                .iter()
                .copied()
                .map(TypeScriptType::strict),
        );

        if body.contains("__rust_result.take(") {
            let ReturnType::Type(_, rust_return_type) = &method.sig.output else {
                return Err("question-mark propagation requires Option or Result".into());
            };

            let boundary = match RustExpressionTypes::type_name(rust_return_type).as_deref() {
                Some("Result") => {
                    let error = RustExpressionTypes::type_argument(rust_return_type, 1)
                        .ok_or("Result requires an error type")?;

                    let error =
                        Self::transpile_signature_type(owner, &error, context, self.runtime)?;

                    let expression = error.expression().to_owned();

                    types.push(error);

                    format!("new RustResultBoundary<{expression}>()")
                }

                Some("Option") => "new RustOptionBoundary()".to_owned(),

                _ => {
                    return Err("unsupported question-mark propagation return type".into());
                }
            };

            let statements = body
                .lines()
                .map(|line| format!("  {line}\n"))
                .collect::<String>();

            body = format!(
                "    const __rust_result = {boundary};\n\
                 \x20   try {{\n\
                 {statements}\
                 \x20   }} catch (error) {{\n\
                 \x20     return __rust_result.recover(error);\n\
                 \x20   }}\n"
            );
        }

        Ok(format!(
            "  {visibility}{static_keyword}{async_keyword} {}({}): {return_type} {{\n{}  }}\n",
            TypeScriptIdentifiers::method_name(&method.sig.ident.to_string(),),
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
        modules: &BTreeMap<String, String>,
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

        let mut numeric_imports = BTreeSet::new();

        for name in [
            "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128",
        ] {
            if body.contains(&format!("{name}("))
                && let Some(numeric_type) = RustTypeTranspiledIntoTs::from_rust_ident(name)
                && types
                    .iter()
                    .any(|ty| ty.strict_types().contains(&numeric_type))
            {
                numeric_imports.insert(name);
            }
        }

        if !numeric_imports.is_empty() {
            lines.insert(format!(
                "import {{ {} }} from \"./rust_types\";",
                numeric_imports.into_iter().collect::<Vec<_>>().join(", "),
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
                if named == owner || matches!(named.as_str(), "Set" | "Map") {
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
                let module = modules
                    .get(named)
                    .cloned()
                    .unwrap_or_else(|| format!("./{}", Self::snake_case(named)));

                lines.insert(format!("import {{ {named} }} from {module:?};"));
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
            let helpers = [
                "RustOptionBoundary",
                "RustResultBoundary",
                "rustCheckedInteger",
                "rustMapGet",
                "rustMapInsert",
                "rustBTreeEntries",
                "rustSkip",
                "rustSplitOnce",
                "rustParseInteger",
                "rustAndThen",
                "rustIndex",
                "rustCollect",
                "rustFilter",
                "rustFind",
                "rustIter",
                "rustLen",
                "rustMap",
                "rustMapErr",
                "rustOkOr",
                "rustOptionMap",
                "rustOptionUnwrap",
                "rustOptionUnwrapOr",
                "rustToVec",
                "rustTry",
                "rustUnwrap",
                "rustUnwrapOr",
            ];

            let imports = helpers
                .into_iter()
                .filter(|helper| {
                    body.contains(&format!("{helper}(")) || body.contains(&format!("{helper}<"))
                })
                .collect::<BTreeSet<_>>();

            if !imports.is_empty() {
                lines.insert(format!(
                    "import {{ {} }} from \"./rust_runtime\";",
                    imports.into_iter().collect::<Vec<_>>().join(", "),
                ));
            }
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
