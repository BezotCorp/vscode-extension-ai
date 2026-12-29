use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::{FnArg, ImplItem, Item, ItemImpl, Pat, ReturnType, Type, Visibility};

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeScriptFile, TypeScriptText, TypeScriptType},
    ecosystem_rust::{
        DerivedDefault, ImplOwner, RustIdentifier, RustProgram, RustSourceContext, SerdeAttributes,
        SynTypeReading,
    },
    language_mappings::{RustName, RustResultTs, RustRuntimeTs, RustTypeTranspiledIntoTs},
    transpilation::{
        BehaviorEmission, ExecutableEntry, SemanticItems, TypeScriptDefaultMethod,
        TypeScriptExpressionEmitter, TypeScriptImports, TypeTranspiler,
    },
};

pub(crate) struct TypeScriptBehaviorEmitter<'a> {
    semantic_items: &'a [Item],
    environment: Option<JsEnvironment>,
}

impl<'a> TypeScriptBehaviorEmitter<'a> {
    pub(crate) fn new(semantic_items: &'a [Item], environment: Option<JsEnvironment>) -> Self {
        Self {
            semantic_items,
            environment,
        }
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
                    let Some(owner) = implementation.owner() else {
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

            self.validate_serialized_structure(structure, semantic_items)?;

            let mut method_names = BTreeMap::new();

            if structure.derives_default()? {
                method_names.insert((true, "default".to_owned()), "derived Default".to_owned());
            }

            for method in &methods {
                let source = method.sig.ident.to_string();
                let name = str::method_name(&source);

                let is_static = !method
                    .sig
                    .inputs
                    .iter()
                    .any(|input| matches!(input, FnArg::Receiver(_)));

                if name == "constructor"
                    || (is_static
                        && matches!(
                            name.as_str(),
                            "prototype" | "name" | "length" | "caller" | "arguments"
                        ))
                {
                    return Err(format!(
                        "reserved TypeScript method name: {owner}::{source} maps to {name}",
                    )
                    .into());
                }

                if let Some(previous) =
                    method_names.insert((is_static, name.clone()), source.clone())
                {
                    return Err(format!(
                        "TypeScript method name collision in {owner}: {previous} and {source} map to {name}",
                    )
                    .into());
                }
            }

            let mut types = Vec::<TypeScriptType<RustTypeTranspiledIntoTs>>::new();

            let mut fields = Vec::new();

            for field in structure.fields.iter() {
                let Some(identifier) = &field.ident else {
                    return Err(
                        format!("reachable tuple struct {owner} is not supported yet").into(),
                    );
                };

                let generated =
                    TypeTranspiler::new(self.semantic_items, &[], &context, self.environment)
                        .transpile(&field.ty)?;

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

                if !RustRuntimeTs::helpers_used_by(&generated).is_empty() {
                    owner_uses_rust_runtime = true;
                }

                generated_methods.push_str(&generated);

                generated_methods.push('\n');
            }

            if structure.derives_default()? {
                let transpiler =
                    TypeTranspiler::new(self.semantic_items, &[], &context, self.environment);

                generated_methods.push_str(
                    &TypeScriptDefaultMethod::new(structure, &owner, semantic_items, &transpiler)
                        .render(&mut types)?,
                );
            }

            let mut content = String::new();

            if types
                .iter()
                .any(|generated| generated.named_types().contains(RustResultTs::NAME))
            {
                owner_uses_rust_runtime = true;
            }

            uses_rust_runtime |= owner_uses_rust_runtime;

            let imports = TypeScriptImports::new(
                &owner,
                &types,
                owner_uses_rust_runtime,
                &generated_methods,
                modules,
            )
            .render();

            if !imports.is_empty() {
                content.push_str(&imports);

                content.push('\n');
            }

            content.push_str(&format!("export class {owner} {{\n"));

            for (name, generated, public) in &fields {
                let visibility = if *public { "public" } else { "private" };

                let name = semantic_items.typescript_field_name(&owner, name);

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
                    let name = str::source_name(name);

                    content.push_str(&format!("    {name}: {};\n", generated.expression()));
                }

                content.push_str("  }) {\n");

                for (name, _, _) in &fields {
                    let field = semantic_items.typescript_field_name(&owner, name);

                    let name = str::source_name(name);

                    content.push_str(&format!("    this.{field} = values.{name};\n"));
                }

                content.push_str("  }\n\n");
            }

            content.push_str(&generated_methods);

            content.push_str("}\n");

            let declarations = types
                .iter()
                .flat_map(|generated| generated.declarations().iter().copied())
                .collect();

            files.push(TypeScriptFile::new(
                owner.clone(),
                PathBuf::from(format!("{}.ts", str::snake_case(&owner,),)),
                content,
                declarations,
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

            let type_transpiler =
                TypeTranspiler::new(self.semantic_items, &[], &context, self.environment);

            files.push(main.typescript_executable(semantic_items, modules, &type_transpiler)?);

            uses_rust_runtime = true;
        }

        Ok(BehaviorEmission::new(
            files,
            value_exports,
            uses_rust_runtime,
        ))
    }

    fn method(
        &self,
        owner: &str,
        method: &syn::ImplItemFn,
        context: &RustSourceContext,
        items: &[Item],
        types: &mut Vec<TypeScriptType<RustTypeTranspiledIntoTs>>,
    ) -> Result<String, Box<dyn Error>> {
        let has_receiver = method
            .sig
            .inputs
            .iter()
            .any(|input| matches!(input, FnArg::Receiver(_)));

        let type_transpiler =
            TypeTranspiler::new(self.semantic_items, &[], context, self.environment);

        let mut emitter = TypeScriptExpressionEmitter::new(
            owner.to_owned(),
            items,
            &method.sig,
            &type_transpiler,
        );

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

                    let generated = self.transpile_signature_type(owner, &argument.ty, context)?;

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
                    let generated = self.transpile_signature_type(owner, rust_type, context)?;

                    let result = generated.expression().to_owned();

                    types.push(generated);

                    result
                }
            }
        };

        let returns_value = return_type != "void";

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

        let mut body = emitter.block_with_tail(&method.block, 4, returns_value)?;

        types.extend(
            emitter
                .numeric_types()
                .iter()
                .copied()
                .map(RustTypeTranspiledIntoTs::typescript_type),
        );

        if body.contains("__rust_result.take(") {
            let ReturnType::Type(_, rust_return_type) = &method.sig.output else {
                return Err("question-mark propagation requires Option or Result".into());
            };

            let boundary = match syn::Type::type_name(rust_return_type).as_deref() {
                Some("Result") => {
                    let error = syn::Type::type_argument(rust_return_type, 1)
                        .ok_or("Result requires an error type")?;

                    let error = self.transpile_signature_type(owner, &error, context)?;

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
            str::method_name(&method.sig.ident.to_string(),),
            parameters.join(", "),
            body,
        ))
    }

    fn validate_serialized_structure(
        &self,
        structure: &syn::ItemStruct,
        semantic_items: &[Item],
    ) -> Result<(), Box<dyn Error>> {
        if !SerdeAttributes::has_serialized_representation(&structure.attrs) {
            return Ok(());
        }

        let owner = structure.ident.to_string();

        let attributes = SerdeAttributes::parse(&structure.attrs)?;

        let syn::Fields::Named(fields) = &structure.fields else {
            return Err(format!(
                "serialized structure {owner} cannot be represented by an object class"
            )
            .into());
        };

        for field in &fields.named {
            let identifier = field
                .ident
                .as_ref()
                .ok_or("missing named structure field")?;

            let name = identifier.to_string();

            let field_attributes = SerdeAttributes::parse(&field.attrs)?;

            if field_attributes.skipped() {
                return Err(format!(
                    "serialized class {owner}::{name} requires explicit serialization for skipped fields"
                ).into());
            }

            let serialized_name =
                field_attributes.serialized_field_name(&name, attributes.rename_all())?;

            let class_name = semantic_items.typescript_field_name(&owner, &name);

            if serialized_name != class_name {
                return Err(format!(
                    "serialized class {owner}::{name} has incompatible field names:                      serialized as {serialized_name}, emitted as {class_name}"
                ).into());
            }

            if field
                .attrs
                .iter()
                .any(|attribute| attribute.path().is_ident("serde"))
            {
                return Err(format!(
                    "serialized class {owner}::{name} requires explicit handling of field serialization attributes"
                ).into());
            }
        }

        Ok(())
    }

    fn transpile_signature_type(
        &self,
        owner: &str,
        rust_type: &Type,
        context: &RustSourceContext,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        let mut generated =
            TypeTranspiler::new(self.semantic_items, &[], context, self.environment)
                .transpile(rust_type)?;

        generated.replace_named_type("Self", owner);

        Ok(generated)
    }
}
