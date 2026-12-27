use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::{Fields, Visibility};

use crate::{
    ecosystem_ecmascript::{
        JsEnvironment, TypeScriptFile, TypeScriptGenerics, TypeScriptImport, TypeScriptText,
        TypeScriptType,
    },
    ecosystem_rust::{GenericParameters, RustDeclaration, RustSourceContext, SerdeAttributes},
    language_mappings::RustTypeTranspiledIntoTs,
    transpilation::TypeTranspiler,
};

pub(crate) struct TypeScriptEmitter {
    known_types: BTreeMap<String, String>,
    environment: Option<JsEnvironment>,
}

impl TypeScriptEmitter {
    pub(crate) fn new(
        known_types: BTreeMap<String, String>,
        environment: Option<JsEnvironment>,
    ) -> Self {
        Self {
            known_types,
            environment,
        }
    }

    pub(crate) fn emit(
        &self,
        declaration: &RustDeclaration,
    ) -> Result<TypeScriptFile<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        let name = declaration.name();

        let generic_parameters = declaration.generics().parameter_names()?;

        let mut generated = match declaration {
            RustDeclaration::Struct { item, context, .. } => {
                self.emit_struct(item, &generic_parameters, context)?
            }

            RustDeclaration::Enum { item, context, .. } => {
                self.emit_enum(item, &generic_parameters, context)?
            }

            RustDeclaration::Alias { item, context, .. } => {
                TypeTranspiler::new(&generic_parameters, context, self.environment)
                    .transpile(&item.ty)?
            }
        };

        generated.remove_named_type(&name);

        let generic_declaration = TypeScriptGenerics::new(&generic_parameters).render();

        let body = format!(
            "export type {name}{generic_declaration} = {};\n",
            generated.expression(),
        );

        let imports = self.imports(
            &name,
            generated.named_types(),
            generated.external_imports(),
            generated.declarations(),
        )?;

        let content = if imports.is_empty() {
            body
        } else {
            format!("{imports}\n{body}")
        };

        let path = PathBuf::from(format!("{}.ts", name.snake_case()));

        Ok(TypeScriptFile::new(
            name,
            path,
            content,
            generated.declarations().clone(),
        ))
    }

    fn emit_struct(
        &self,
        item: &syn::ItemStruct,
        generic_parameters: &[String],
        context: &RustSourceContext,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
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
                        TypeTranspiler::new(generic_parameters, context, self.environment)
                            .transpile(&field.ty)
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
        generic_parameters: &[String],
        context: &RustSourceContext,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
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
                    str::typescript_property_name(tag),
                    TypeScriptType::raw(str::typescript_string_literal(&variant_name)),
                );

                if let Some(content) = attributes.content() {
                    match &variant.fields {
                        Fields::Unit => TypeScriptType::object(vec![tag_field]),

                        _ => TypeScriptType::object(vec![
                            tag_field,
                            (str::typescript_property_name(content), payload),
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
                    Fields::Unit => {
                        TypeScriptType::raw(str::typescript_string_literal(&variant_name))
                    }

                    _ => TypeScriptType::object(vec![(
                        str::typescript_property_name(&variant_name),
                        payload,
                    )]),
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
        generic_parameters: &[String],
        context: &RustSourceContext,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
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
                        TypeTranspiler::new(generic_parameters, context, self.environment)
                            .transpile(&field.ty)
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
        generic_parameters: &[String],
        context: &RustSourceContext,
        public_only: bool,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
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

            let generated = TypeTranspiler::new(generic_parameters, context, self.environment)
                .transpile(&field.ty)?;

            generated_fields.push((str::typescript_property_name(&serialized_name), generated));
        }

        Ok(TypeScriptType::object(generated_fields))
    }

    fn imports(
        &self,
        current_type: &str,
        named_types: &BTreeSet<String>,
        external_imports: &BTreeMap<String, BTreeSet<String>>,
        declarations: &BTreeSet<RustTypeTranspiledIntoTs>,
    ) -> Result<String, Box<dyn Error>> {
        let mut lines = Vec::new();

        for (module, imports) in external_imports {
            lines.push(
                TypeScriptImport::new(
                    module,
                    &(imports.iter().cloned().collect::<Vec<_>>().join(", ")),
                )
                .render_type(),
            );
        }

        if !declarations.is_empty() {
            let names = declarations
                .iter()
                .map(|strict_type| strict_type.typescript_name())
                .collect::<Vec<_>>()
                .join(", ");

            lines.push(TypeScriptImport::new("./rust_types", &names).render_type());
        }

        for dependency in named_types {
            if dependency == current_type || matches!(dependency.as_str(), "Set" | "Map") {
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

            lines.push(TypeScriptImport::new(module, dependency).render_type());
        }

        Ok(lines.join("\n"))
    }
}
