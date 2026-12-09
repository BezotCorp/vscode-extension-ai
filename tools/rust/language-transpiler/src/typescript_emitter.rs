use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::{Fields, GenericParam, Generics, Visibility};

use crate::{
    rust_declaration::RustDeclaration, rust_source_context::RustSourceContext,
    serde_attributes::SerdeAttributes, type_transpiler::TypeTranspiler,
    typescript_file::TypeScriptFile, typescript_runtime::TypeScriptRuntime,
    typescript_type::TypeScriptType,
};

pub(crate) struct TypeScriptEmitter {
    known_types: BTreeMap<String, String>,
    runtime: TypeScriptRuntime,
}

impl TypeScriptEmitter {
    pub(crate) fn new(known_types: BTreeMap<String, String>, runtime: TypeScriptRuntime) -> Self {
        Self {
            known_types,
            runtime,
        }
    }

    pub(crate) fn emit(
        &self,
        declaration: &RustDeclaration,
    ) -> Result<TypeScriptFile, Box<dyn Error>> {
        let name = declaration.name();

        let generic_parameters = Self::generic_parameters(declaration.generics())?;

        let context = declaration.context();

        let mut generated = match declaration {
            RustDeclaration::Struct { item, .. } => {
                self.emit_struct(item, &generic_parameters, context)?
            }

            RustDeclaration::Enum { item, .. } => {
                self.emit_enum(item, &generic_parameters, context)?
            }

            RustDeclaration::Alias { item, .. } => {
                TypeTranspiler::transpile(&item.ty, &generic_parameters, context, self.runtime)?
            }
        };

        generated.remove_named_type(&name);

        let generic_declaration = Self::generic_declaration(declaration.generics())?;

        let body = format!(
            "export type {name}{generic_declaration} = {};\n",
            generated.expression(),
        );

        let imports = self.imports(
            &name,
            generated.named_types(),
            generated.external_imports(),
            generated.strict_types(),
        )?;

        let content = if imports.is_empty() {
            body
        } else {
            format!("{imports}\n{body}")
        };

        Ok(TypeScriptFile::new(
            name,
            PathBuf::from(format!("{}.ts", declaration.output_stem()?,)),
            content,
            generated.strict_types().clone(),
        ))
    }

    fn emit_struct(
        &self,
        item: &syn::ItemStruct,
        generic_parameters: &BTreeSet<String>,
        context: &RustSourceContext,
    ) -> Result<TypeScriptType, Box<dyn Error>> {
        let attributes = SerdeAttributes::parse(&item.attrs)?;

        if attributes.untagged() || attributes.tag().is_some() || attributes.content().is_some() {
            return Err(format!(
                "serde enum representation attributes are invalid on struct {}",
                item.ident,
            )
            .into());
        }

        match &item.fields {
            Fields::Unit => Ok(TypeScriptType::raw("object")),

            Fields::Unnamed(fields) => {
                let values = fields
                    .unnamed
                    .iter()
                    .filter(|field| matches!(field.vis, Visibility::Public(_)))
                    .map(|field| {
                        TypeTranspiler::transpile(
                            &field.ty,
                            generic_parameters,
                            context,
                            self.runtime,
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                match values.len() {
                    0 => Ok(TypeScriptType::raw("object")),

                    1 => Ok(values.into_iter().next().expect("one value")),

                    _ => Ok(TypeScriptType::tuple(values)),
                }
            }

            Fields::Named(fields) => self.emit_named_fields(
                fields.named.iter(),
                attributes.rename_all(),
                generic_parameters,
                context,
                true,
            ),
        }
    }

    fn emit_enum(
        &self,
        item: &syn::ItemEnum,
        generic_parameters: &BTreeSet<String>,
        context: &RustSourceContext,
    ) -> Result<TypeScriptType, Box<dyn Error>> {
        let attributes = SerdeAttributes::parse(&item.attrs)?;

        if attributes.content().is_some() && attributes.tag().is_none() {
            return Err(
                format!("enum {} uses serde content without serde tag", item.ident,).into(),
            );
        }

        let mut variants = Vec::new();

        for variant in &item.variants {
            let variant_attributes = SerdeAttributes::parse(&variant.attrs)?;

            if variant_attributes.skipped() {
                continue;
            }

            let variant_name = variant_attributes
                .serialized_name(&variant.ident.to_string(), attributes.rename_all())?;

            let payload = self.emit_variant_payload(
                &variant.fields,
                variant_attributes
                    .rename_all()
                    .or(attributes.rename_all_fields()),
                generic_parameters,
                context,
            )?;

            let generated = if attributes.untagged() {
                match &variant.fields {
                    Fields::Unit => TypeScriptType::raw("null"),

                    _ => payload,
                }
            } else if let Some(tag) = attributes.tag() {
                let tag_field = (
                    Self::property_name(tag),
                    TypeScriptType::raw(Self::string_literal(&variant_name)),
                );

                if let Some(content) = attributes.content() {
                    match &variant.fields {
                        Fields::Unit => TypeScriptType::object(vec![tag_field]),

                        _ => TypeScriptType::object(vec![
                            tag_field,
                            (Self::property_name(content), payload),
                        ]),
                    }
                } else {
                    match &variant.fields {
                        Fields::Unit => TypeScriptType::object(vec![tag_field]),

                        Fields::Named(_) => TypeScriptType::intersection(
                            TypeScriptType::object(vec![tag_field]),
                            payload,
                        ),

                        Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                            TypeScriptType::intersection(
                                TypeScriptType::object(vec![tag_field]),
                                payload,
                            )
                        }

                        Fields::Unnamed(_) => {
                            return Err(format!(
                                "internally tagged enum {} contains tuple variant {}",
                                item.ident, variant.ident,
                            )
                            .into());
                        }
                    }
                }
            } else {
                match &variant.fields {
                    Fields::Unit => TypeScriptType::raw(Self::string_literal(&variant_name)),

                    _ => {
                        TypeScriptType::object(vec![(Self::property_name(&variant_name), payload)])
                    }
                }
            };

            variants.push(generated);
        }

        if variants.is_empty() {
            return Err(format!("enum {} has no serializable variants", item.ident,).into());
        }

        Ok(TypeScriptType::union(variants))
    }

    fn emit_variant_payload(
        &self,
        fields: &Fields,
        rename_all: Option<&str>,
        generic_parameters: &BTreeSet<String>,
        context: &RustSourceContext,
    ) -> Result<TypeScriptType, Box<dyn Error>> {
        match fields {
            Fields::Unit => Ok(TypeScriptType::raw("null")),

            Fields::Named(fields) => self.emit_named_fields(
                fields.named.iter(),
                rename_all,
                generic_parameters,
                context,
                false,
            ),

            Fields::Unnamed(fields) => {
                let values = fields
                    .unnamed
                    .iter()
                    .map(|field| {
                        TypeTranspiler::transpile(
                            &field.ty,
                            generic_parameters,
                            context,
                            self.runtime,
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                if values.len() == 1 {
                    Ok(values.into_iter().next().expect("one value"))
                } else {
                    Ok(TypeScriptType::tuple(values))
                }
            }
        }
    }

    fn emit_named_fields<'a>(
        &self,
        fields: impl Iterator<Item = &'a syn::Field>,
        rename_all: Option<&str>,
        generic_parameters: &BTreeSet<String>,
        context: &RustSourceContext,
        public_only: bool,
    ) -> Result<TypeScriptType, Box<dyn Error>> {
        let mut generated_fields = Vec::new();

        for field in fields {
            if public_only && !matches!(field.vis, Visibility::Public(_)) {
                continue;
            }

            let field_attributes = SerdeAttributes::parse(&field.attrs)?;

            if field_attributes.skipped() {
                continue;
            }

            if field_attributes.flatten() {
                return Err("serde flatten requires an explicit transpilation rule".into());
            }

            let rust_name = field
                .ident
                .as_ref()
                .ok_or("named Rust field has no identifier")?
                .to_string();

            let serialized_name = field_attributes.serialized_name(&rust_name, rename_all)?;

            let generated =
                TypeTranspiler::transpile(&field.ty, generic_parameters, context, self.runtime)?;

            generated_fields.push((Self::property_name(&serialized_name), generated));
        }

        Ok(TypeScriptType::object(generated_fields))
    }

    fn imports(
        &self,
        current_type: &str,
        named_types: &BTreeSet<String>,
        external_imports: &BTreeMap<String, BTreeSet<String>>,
        strict_types: &BTreeSet<crate::rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs>,
    ) -> Result<String, Box<dyn Error>> {
        let mut lines = Vec::new();

        for (module, imports) in external_imports {
            lines.push(format!(
                "import type {{ {} }} from {:?};",
                imports.iter().cloned().collect::<Vec<_>>().join(", "),
                module,
            ));
        }

        if !strict_types.is_empty() {
            let names = strict_types
                .iter()
                .map(|strict_type| strict_type.typescript_name())
                .collect::<Vec<_>>()
                .join(", ");

            lines.push(format!("import type {{ {names} }} from \"./rust_types\";"));
        }

        for dependency in named_types {
            if dependency == current_type || dependency == "Set" {
                continue;
            }

            let module = self
                .known_types
                .get(dependency)
                .ok_or_else(|| {
                    format!(
                        "Rust type {current_type} references {dependency}, but {dependency} is not declared in this crate and has no built-in mapping"
                    )
                })?;

            lines.push(format!(
                "import type {{ {dependency} }} from \"./{module}\";"
            ));
        }

        Ok(lines.join("\n"))
    }

    fn generic_parameters(generics: &Generics) -> Result<BTreeSet<String>, Box<dyn Error>> {
        let mut result = BTreeSet::new();

        for parameter in &generics.params {
            match parameter {
                GenericParam::Lifetime(_) => {}

                GenericParam::Type(parameter) => {
                    result.insert(parameter.ident.to_string());
                }

                GenericParam::Const(parameter) => {
                    return Err(format!(
                        "const generic parameter {} is not supported yet",
                        parameter.ident,
                    )
                    .into());
                }
            }
        }

        Ok(result)
    }

    fn generic_declaration(generics: &Generics) -> Result<String, Box<dyn Error>> {
        let parameters = Self::generic_parameters(generics)?;

        if parameters.is_empty() {
            Ok(String::new())
        } else {
            Ok(format!(
                "<{}>",
                parameters.into_iter().collect::<Vec<_>>().join(", "),
            ))
        }
    }

    fn property_name(name: &str) -> String {
        let mut characters = name.chars();

        let valid = match characters.next() {
            Some(first) if first == '_' || first == '$' || first.is_ascii_alphabetic() => {
                characters.all(|character| {
                    character == '_' || character == '$' || character.is_ascii_alphanumeric()
                })
            }

            _ => false,
        };

        if valid {
            name.to_owned()
        } else {
            Self::string_literal(name)
        }
    }

    fn string_literal(value: &str) -> String {
        format!("{value:?}")
    }
}
