use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::{FnArg, ImplItem, Item, ItemImpl, Pat, ReturnType, Type, Visibility};

use crate::{
    ecosystem_ecmascript::{
        ImportedSymbol, JsEnvironment, TypeScriptFile, TypeScriptText, TypeScriptType,
    },
    ecosystem_rust::{
        DerivedDefault, ImplOwner, RustExpressionTypes, RustIdentifier, RustProgram,
        SerdeAttributes, SynTypeReading,
    },
    language_mappings::RustTypeTranspiledIntoTs,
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
        modules: &BTreeMap<String, ImportedSymbol>,
        executable: bool,
    ) -> Result<BehaviorEmission, Box<dyn Error>> {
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

        /* Every class of the package can be imported by its siblings. */
        let mut modules = modules.clone();

        for owner in implementations.keys() {
            if structures.contains_key(owner) {
                modules.entry(owner.clone()).or_insert_with(|| {
                    ImportedSymbol::new(format!("./{}", str::snake_case(owner)), owner.clone())
                });
            }
        }

        let modules = &modules;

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
                let name = str::source_name(&source).to_owned();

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

                if identifier == "__proto__" {
                    return Err(format!("{owner}::__proto__ cannot be a TypeScript field").into());
                }

                let generated = TypeTranspiler::new(self.semantic_items, &[], self.environment)
                    .transpile(&field.ty)?;

                fields.push((
                    identifier.to_string(),
                    generated.clone(),
                    field.vis.clone(),
                    RustExpressionTypes::is_ordered(semantic_items, &owner, &field.ty),
                ));

                types.push(generated);
            }

            let mut generated_methods = Self::members(&owner, &fields, semantic_items);
            let mut taken = BTreeSet::new();

            for method in methods {
                let generated =
                    self.method(&owner, method, semantic_items, &mut types, &mut taken)?;

                generated_methods.push_str(&generated);

                generated_methods.push('\n');
            }

            if structure.derives_default()? {
                let transpiler = TypeTranspiler::new(self.semantic_items, &[], self.environment);

                generated_methods.push_str(
                    &TypeScriptDefaultMethod::new(structure, &owner, semantic_items, &transpiler)
                        .render(&mut types)?,
                );
            }

            let mut content = String::new();

            let (imports, generated_methods, owner_uses_rust_runtime) =
                TypeScriptImports::new(&owner, &types, modules, &taken)
                    .render(&generated_methods)?;

            uses_rust_runtime |= owner_uses_rust_runtime;

            if !imports.is_empty() {
                content.push_str(&imports);

                content.push('\n');
            }

            content.push_str(&format!("export class {owner} {{\n"));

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

            let type_transpiler = TypeTranspiler::new(self.semantic_items, &[], self.environment);

            files.push(main.typescript_executable(semantic_items, modules, &type_transpiler)?);

            uses_rust_runtime = true;
        }

        Ok(BehaviorEmission::new(
            files,
            value_exports,
            uses_rust_runtime,
        ))
    }

    /* The field declarations and the constructor of a class. */
    fn members(
        owner: &str,
        fields: &[(
            String,
            TypeScriptType<RustTypeTranspiledIntoTs>,
            Visibility,
            bool,
        )],
        semantic_items: &[Item],
    ) -> String {
        let mut content = String::new();

        for (name, generated, visibility, _) in fields {
            let visibility = Self::visibility(visibility);
            let name = semantic_items.typescript_field_name(owner, name);

            content.push_str(&format!(
                "  {visibility} {name}: {};\n",
                generated.expression(),
            ));
        }

        if fields.is_empty() {
            return content;
        }

        content.push('\n');

        let visibility = if fields
            .iter()
            .all(|(_, _, visibility, _)| matches!(visibility, Visibility::Public(_)))
        {
            "public"
        } else {
            "private"
        };

        content.push_str(&format!("  {visibility} constructor(values: {{\n"));

        for (name, generated, _, _) in fields {
            let name = str::source_name(name);

            content.push_str(&format!("    {name}: {};\n", generated.expression()));
        }

        content.push_str("  }) {\n");

        for (name, _, _, ordered) in fields {
            let field = semantic_items.typescript_field_name(owner, name);
            let name = str::source_name(name);

            let value = if *ordered {
                format!("\u{1}rustBTreeOrder\u{1}(values.{name})")
            } else {
                format!("values.{name}")
            };

            content.push_str(&format!("    this.{field} = {value};\n"));
        }

        content.push_str("  }\n\n");

        content
    }

    /* Crate-visible members stay callable here but leave the declarations. */
    fn visibility(visibility: &Visibility) -> &'static str {
        match visibility {
            Visibility::Public(_) => "public",
            Visibility::Restricted(_) => "/** @internal */\n  public",
            Visibility::Inherited => "private",
        }
    }

    fn method(
        &self,
        owner: &str,
        method: &syn::ImplItemFn,
        items: &[Item],
        types: &mut Vec<TypeScriptType<RustTypeTranspiledIntoTs>>,
        taken: &mut BTreeSet<String>,
    ) -> Result<String, Box<dyn Error>> {
        let has_receiver = method
            .sig
            .inputs
            .iter()
            .any(|input| matches!(input, FnArg::Receiver(_)));

        let type_transpiler = TypeTranspiler::new(self.semantic_items, &[], self.environment);

        self.validate_parameters(owner, &method.sig)?;

        let mut emitter = TypeScriptExpressionEmitter::new(
            owner.to_owned(),
            items,
            &method.block,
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

                    let generated = self.transpile_signature_type(owner, &argument.ty)?;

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
                    let generated = self.transpile_signature_type(owner, rust_type)?;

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

        let visibility = Self::visibility(&method.vis);

        let static_keyword = if has_receiver { "" } else { " static" };

        let async_keyword = if method.sig.asyncness.is_some() {
            " async"
        } else {
            ""
        };

        let mut body = emitter.block_with_tail(&method.block, 4, returns_value)?;

        taken.extend(emitter.taken_names());

        /* A BTree collection received from JavaScript may be in any order. */
        for input in &method.sig.inputs {
            if let FnArg::Typed(argument) = input
                && let Pat::Ident(identifier) = argument.pat.as_ref()
                && RustExpressionTypes::is_ordered(items, owner, &argument.ty)
            {
                let name = emitter.parameter_name(&identifier.ident.to_string());

                body = format!("    \u{1}rustBTreeOrder\u{1}({name});\n{body}");
            }
        }

        types.extend(
            emitter
                .numeric_types()
                .iter()
                .copied()
                .map(RustTypeTranspiledIntoTs::typescript_type),
        );

        if let Some(boundary_name) = emitter.boundary() {
            let rust_return_type = emitter
                .resolved_return_type()
                .ok_or("question-mark propagation requires Option or Result")?;

            let boundary = match syn::Type::type_name(&rust_return_type).as_deref() {
                Some("Result") => {
                    let error = syn::Type::type_argument(&rust_return_type, 1)
                        .ok_or("Result requires an error type")?;

                    let error = self.transpile_signature_type(owner, &error)?;

                    let expression = error.expression().to_owned();

                    types.push(error);

                    format!("new \u{1}RustResultBoundary\u{1}<{expression}>()")
                }

                Some("Option") => "new \u{1}RustOptionBoundary\u{1}()".to_owned(),

                _ => {
                    return Err("unsupported question-mark propagation return type".into());
                }
            };

            let statements = body
                .lines()
                .map(|line| format!("  {line}\n"))
                .collect::<String>();

            body = format!(
                "    const {boundary_name} = {boundary};\n\
                 \x20   try {{\n\
                 {statements}\
                 \x20   }} catch (error) {{\n\
                 \x20     return {boundary_name}.recover(error);\n\
                 \x20   }}\n"
            );
        }

        Ok(format!(
            "  {visibility}{static_keyword}{async_keyword} {}({}): {return_type} {{\n{}  }}\n",
            str::source_name(&method.sig.ident.to_string()),
            parameters.join(", "),
            body,
        ))
    }

    /* By-value and by-reference parameters must keep Rust's aliasing. */
    fn validate_parameters(
        &self,
        owner: &str,
        signature: &syn::Signature,
    ) -> Result<(), Box<dyn Error>> {
        let types = RustExpressionTypes::new(self.semantic_items, owner.to_owned(), signature);

        for input in &signature.inputs {
            let FnArg::Typed(argument) = input else {
                continue;
            };

            if let Type::Reference(reference) = argument.ty.as_ref()
                && reference.mutability.is_some()
                && types.operand_of(&reference.elem).has_value_identity()
            {
                return Err(format!(
                    "{owner}::{} mutates a primitive through a reference",
                    signature.ident
                )
                .into());
            }

            if matches!(argument.pat.as_ref(), Pat::Ident(pattern) if pattern.mutability.is_some())
                && types
                    .canonical(&argument.ty)
                    .is_some_and(|ty| types.is_copy_composite(&ty))
            {
                return Err(format!(
                    "{owner}::{} mutates a copied composite parameter",
                    signature.ident
                )
                .into());
            }
        }

        Ok(())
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
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        let mut generated =
            TypeTranspiler::new(self.semantic_items, &[], self.environment).transpile(rust_type)?;

        generated.replace_named_type("Self", owner);

        Ok(generated)
    }
}
