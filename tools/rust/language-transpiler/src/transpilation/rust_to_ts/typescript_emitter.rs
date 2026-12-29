use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use syn::{Fields, Item, Visibility};

use crate::{
    ecosystem_ecmascript::{
        JsEnvironment, TypeScriptFile, TypeScriptGenerics, TypeScriptImport, TypeScriptText,
        TypeScriptType,
    },
    ecosystem_rust::{GenericParameters, RustDeclaration, RustSourceContext, SerdeAttributes},
    language_mappings::RustTypeTranspiledIntoTs,
    transpilation::TypeTranspiler,
};

pub(crate) struct TypeScriptEmitter<'a> {
    semantic_items: &'a [Item],
    known_types: BTreeMap<String, String>,
    environment: Option<JsEnvironment>,
}

impl<'a> TypeScriptEmitter<'a> {
    pub(crate) fn new(
        semantic_items: &'a [Item],
        known_types: BTreeMap<String, String>,
        environment: Option<JsEnvironment>,
    ) -> Self {
        Self {
            semantic_items,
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

            RustDeclaration::Alias { item, context, .. } => TypeTranspiler::new(
                self.semantic_items,
                &generic_parameters,
                context,
                self.environment,
            )
            .transpile(&item.ty)?,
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

        let serialized = SerdeAttributes::has_serialized_representation(&item.attrs);

        match &item.fields {
            Fields::Unit if serialized => Ok(TypeScriptType::raw("null")),

            Fields::Unit => Ok(TypeScriptType::raw("object")),

            Fields::Unnamed(fields) => {
                let values = fields
                    .unnamed
                    .iter()
                    .filter(|field| serialized || matches!(field.vis, Visibility::Public(_)))
                    .map(|field| {
                        if field
                            .attrs
                            .iter()
                            .any(|attribute| attribute.path().is_ident("serde"))
                        {
                            return Err(
                                "serde tuple field attributes require an explicit mapping".into()
                            );
                        }

                        TypeTranspiler::new(
                            self.semantic_items,
                            generic_parameters,
                            context,
                            self.environment,
                        )
                        .transpile(&field.ty)
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                if serialized && fields.unnamed.len() != 1 {
                    return Ok(TypeScriptType::tuple(values));
                }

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
                !serialized,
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

        if attributes.tag().is_some() && attributes.tag() == attributes.content() {
            return Err("serde tag and content must have different names".into());
        }

        let mut variants = Vec::new();
        let mut variant_names = BTreeSet::new();

        for variant in &item.variants {
            let variant_attributes = SerdeAttributes::parse(&variant.attrs)?;

            if variant_attributes.skipped() {
                continue;
            }

            let variant_name = variant_attributes
                .serialized_variant_name(&variant.ident.to_string(), attributes.rename_all())?;

            if !attributes.untagged() && !variant_names.insert(variant_name.clone()) {
                return Err(format!("duplicate serialized enum variant: {variant_name}",).into());
            }

            if attributes.content().is_none()
                && let Some(tag) = attributes.tag()
                && let Fields::Named(fields) = &variant.fields
            {
                for field in &fields.named {
                    let field_attributes = SerdeAttributes::parse(&field.attrs)?;

                    if field_attributes.skipped() {
                        continue;
                    }

                    let name = field_attributes.serialized_field_name(
                        &field
                            .ident
                            .as_ref()
                            .ok_or("missing field identifier")?
                            .to_string(),
                        variant_attributes
                            .rename_all()
                            .or(attributes.rename_all_fields()),
                    )?;

                    if name == tag {
                        return Err(
                            format!("serialized field conflicts with enum tag: {tag}").into()
                        );
                    }
                }
            }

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
                            return Err(
                                "internally tagged newtype variants require object payload analysis"
                                    .into(),
                            );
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
                        if field
                            .attrs
                            .iter()
                            .any(|attribute| attribute.path().is_ident("serde"))
                        {
                            return Err(
                                "serde tuple field attributes require an explicit mapping".into()
                            );
                        }

                        TypeTranspiler::new(
                            self.semantic_items,
                            generic_parameters,
                            context,
                            self.environment,
                        )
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

    fn emit_named_fields<'field>(
        &self,
        fields: impl Iterator<Item = &'field syn::Field>,
        rename_all: Option<&str>,
        generic_parameters: &[String],
        context: &RustSourceContext,
        public_only: bool,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        let mut generated_fields = Vec::new();
        let mut serialized_names = BTreeSet::new();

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

            let serialized_name = field_attributes.serialized_field_name(&rust_name, rename_all)?;

            if !serialized_names.insert(serialized_name.clone()) {
                return Err(format!("duplicate serialized field: {serialized_name}").into());
            }

            let generated = TypeTranspiler::new(
                self.semantic_items,
                generic_parameters,
                context,
                self.environment,
            )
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
