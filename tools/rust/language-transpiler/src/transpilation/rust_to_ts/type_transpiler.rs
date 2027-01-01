use std::{collections::BTreeSet, error::Error};

use syn::{Expr, Fields, Item, Lit, Path, PathSegment, Type};

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeScriptType},
    ecosystem_rust::{PathSegmentArguments, SerdeAttributes},
    language_mappings::{RuntimeTypeTranspiler, RustResultTs, RustTypeTranspiledIntoTs},
};

pub(crate) struct TypeTranspiler<'a> {
    semantic_items: &'a [Item],
    generic_parameters: &'a [String],
    environment: Option<JsEnvironment>,
}

impl<'a> TypeTranspiler<'a> {
    pub(crate) fn new(
        semantic_items: &'a [Item],
        generic_parameters: &'a [String],
        environment: Option<JsEnvironment>,
    ) -> Self {
        Self {
            semantic_items,
            generic_parameters,
            environment,
        }
    }

    pub(crate) fn transpile(
        &self,
        rust_type: &Type,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        match rust_type {
            Type::Path(path) => {
                if path.qself.is_some() {
                    return Err("qualified Rust types are not supported yet".into());
                }

                self.transpile_path(&path.path)
            }

            Type::Reference(reference) => self.transpile(&reference.elem),

            Type::Paren(parenthesized) => self.transpile(&parenthesized.elem),

            Type::Group(group) => self.transpile(&group.elem),

            Type::Slice(slice) => {
                let value = self.transpile(&slice.elem)?;

                Ok(TypeScriptType::array(value))
            }

            Type::Array(array) => {
                let value = self.transpile(&array.elem)?;

                let length = match &array.len {
                    Expr::Lit(expression) => match &expression.lit {
                        Lit::Int(value) => value.base10_parse::<usize>()?,

                        _ => {
                            return Err("Rust array length must be an integer literal".into());
                        }
                    },

                    _ => {
                        return Err("Rust array length must be an integer literal".into());
                    }
                };

                if length > 256 {
                    return Err(format!(
                        "Rust array length {length} is too large to emit as a TypeScript tuple"
                    )
                    .into());
                }

                Ok(TypeScriptType::tuple(
                    (0..length).map(|_| value.clone()).collect(),
                ))
            }

            Type::Tuple(tuple) => {
                if tuple.elems.is_empty() {
                    return Ok(TypeScriptType::raw("null"));
                }

                let values = tuple
                    .elems
                    .iter()
                    .map(|value| self.transpile(value))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(TypeScriptType::tuple(values))
            }

            Type::Never(_) => Ok(TypeScriptType::raw("never")),

            Type::FnPtr(_) => Err(
                "Rust function-pointer types cannot be transpiled to a static TypeScript type"
                    .into(),
            ),

            Type::ImplTrait(_) => {
                Err("Rust impl Trait types cannot be transpiled to a static TypeScript type".into())
            }

            Type::Infer(_) => Err("inferred Rust types cannot be transpiled".into()),

            Type::Macro(_) => {
                Err("macro-generated Rust types cannot be transpiled before macro expansion".into())
            }

            Type::Ptr(_) => Err("raw Rust pointer types cannot be transpiled".into()),

            Type::TraitObject(_) => Err(
                "Rust trait-object types cannot be transpiled to a static TypeScript type".into(),
            ),

            Type::Verbatim(_) => Err("unparsed Rust type syntax cannot be transpiled".into()),

            _ => Err("Rust type is not supported by language-transpiler".into()),
        }
    }

    pub(crate) fn validate_option_payload(&self, rust_type: &Type) -> Result<(), Box<dyn Error>> {
        let mapped = self.transpile(rust_type)?;

        if self.payload_can_be_null(rust_type, &mut BTreeSet::new())?
            || matches!(mapped.expression(), "null" | "unknown" | "any")
            || mapped.expression().ends_with(" | null")
        {
            return Err("Option payload cannot share the null representation of None".into());
        }

        Ok(())
    }

    fn payload_can_be_null(
        &self,
        rust_type: &Type,
        active: &mut BTreeSet<String>,
    ) -> Result<bool, Box<dyn Error>> {
        match rust_type {
            Type::Reference(reference) => self.payload_can_be_null(&reference.elem, active),

            Type::Paren(parenthesized) => self.payload_can_be_null(&parenthesized.elem, active),

            Type::Group(group) => self.payload_can_be_null(&group.elem, active),

            Type::Tuple(tuple) => Ok(tuple.elems.is_empty()),

            Type::Path(path) => {
                let segment = path
                    .path
                    .segments
                    .last()
                    .ok_or("Rust type path has no segment")?;

                let resolved = Self::joined(&path.path);
                let name = segment.ident.to_string();
                let name = name.as_str();
                let local = path.path.segments.len() == 1;

                if self
                    .generic_parameters
                    .iter()
                    .any(|parameter| parameter == name)
                {
                    return Err(format!(
                        "cannot guarantee a non-null representation for generic Option payload {name}"
                    ).into());
                }

                for item in self.semantic_items.iter().filter(|_| local) {
                    match item {
                        Item::Type(alias) if alias.ident == name => {
                            if !alias.generics.params.is_empty() {
                                return Err(format!(
                                    "generic alias {name} requires explicit substitution before checking Option representation"
                                ).into());
                            }

                            if !active.insert(name.to_owned()) {
                                return Err(format!("cyclic Rust type alias: {name}").into());
                            }

                            let result = self.payload_can_be_null(&alias.ty, active);

                            active.remove(name);

                            return result;
                        }

                        Item::Struct(structure) if structure.ident == name => {
                            if !SerdeAttributes::has_serialized_representation(&structure.attrs) {
                                return Ok(false);
                            }

                            match &structure.fields {
                                Fields::Unit => return Ok(true),

                                Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                                    if !structure.generics.params.is_empty() {
                                        return Err(format!(
                                            "generic newtype {name} requires explicit substitution before checking Option representation"
                                        ).into());
                                    }

                                    if !active.insert(name.to_owned()) {
                                        return Err(format!(
                                            "recursive nullable Rust representation: {name}"
                                        )
                                        .into());
                                    }

                                    let field =
                                        fields.unnamed.first().ok_or("missing newtype field")?;

                                    let result = self.payload_can_be_null(&field.ty, active);

                                    active.remove(name);

                                    return result;
                                }

                                _ => return Ok(false),
                            }
                        }

                        Item::Enum(enumeration) if enumeration.ident == name => {
                            let attributes = SerdeAttributes::parse(&enumeration.attrs)?;

                            if !attributes.untagged() {
                                return Ok(false);
                            }

                            if !active.insert(name.to_owned()) {
                                return Err(format!(
                                    "recursive untagged Rust representation: {name}"
                                )
                                .into());
                            }

                            let result = (|| {
                                for variant in &enumeration.variants {
                                    match &variant.fields {
                                        Fields::Unit => return Ok(true),

                                        Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                                            if !enumeration.generics.params.is_empty() {
                                                return Err(format!(
                                                    "generic untagged enum {name} requires explicit substitution before checking Option representation"
                                                ).into());
                                            }

                                            let field = fields
                                                .unnamed
                                                .first()
                                                .ok_or("missing enum payload")?;

                                            if self.payload_can_be_null(&field.ty, active)? {
                                                return Ok(true);
                                            }
                                        }

                                        _ => {}
                                    }
                                }

                                Ok(false)
                            })();

                            active.remove(name);

                            return result;
                        }

                        _ => {}
                    }
                }

                match name {
                    "Option" => Ok(true),

                    "Box" | "Rc" | "Arc" => {
                        self.payload_can_be_null(segment.single_type_argument()?, active)
                    }

                    "Cow" => {
                        let arguments = segment.type_arguments()?;
                        let value = arguments.last().ok_or("Cow requires a value type")?;

                        self.payload_can_be_null(value, active)
                    }

                    "Value" if resolved == "serde_json::Value" => Ok(true),

                    _ => Ok(false),
                }
            }

            _ => Ok(false),
        }
    }

    fn joined(path: &Path) -> String {
        path.segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::")
    }

    fn declares(&self, name: &str) -> bool {
        self.semantic_items.iter().any(|item| match item {
            Item::Struct(item) => item.ident == name,
            Item::Enum(item) => item.ident == name,
            Item::Type(item) => item.ident == name,
            _ => false,
        })
    }

    fn named(
        &self,
        name: String,
        segment: &PathSegment,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        let arguments = segment
            .type_arguments()?
            .into_iter()
            .map(|argument| self.transpile(argument))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(TypeScriptType::named(name, arguments))
    }

    fn transpile_path(
        &self,
        path: &Path,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        let segment = path
            .segments
            .last()
            .ok_or("Rust type path has no segment")?;

        let rust_name = segment.ident.to_string();
        let resolved_path = Self::joined(path);
        let single = path.segments.len() == 1;

        if single && self.generic_parameters.contains(&rust_name) {
            return Ok(TypeScriptType::raw(rust_name));
        }

        /* A declaration of the crate wins over the standard type it shadows. */
        if single && self.declares(&rust_name) {
            return self.named(rust_name, segment);
        }

        if single && let Some(strict_type) = RustTypeTranspiledIntoTs::from_rust_ident(&rust_name) {
            return Ok(strict_type.typescript_type());
        }

        if let Some(strict_type) = RustTypeTranspiledIntoTs::from_rust_path(&resolved_path) {
            return Ok(strict_type.typescript_type());
        }

        if let Some(result) = RuntimeTypeTranspiler::new(self.environment).transpile(&resolved_path)
        {
            return result;
        }

        let standard = single
            || resolved_path == "serde_json::Value"
            || path.segments.first().is_some_and(|first| {
                matches!(first.ident.to_string().as_str(), "std" | "core" | "alloc")
            });

        if !standard {
            return Err(format!("unresolved Rust type: {resolved_path}").into());
        }

        match rust_name.as_str() {
            "bool" => Ok(TypeScriptType::raw("boolean")),

            "String" | "str" => Ok(TypeScriptType::raw("string")),

            "f64" => Ok(TypeScriptType::raw("number")),

            "Option" => {
                let value = segment.single_type_argument()?;
                self.validate_option_payload(value)?;

                Ok(TypeScriptType::nullable(self.transpile(value)?))
            }

            "Vec" => {
                let value = segment.single_type_argument()?;

                Ok(TypeScriptType::array(self.transpile(value)?))
            }

            "Box" | "Rc" | "Arc" => {
                let value = segment.single_type_argument()?;

                self.transpile(value)
            }

            "Cow" => {
                let arguments = segment.type_arguments()?;

                let value = arguments.last().ok_or("Cow requires a value type")?;

                self.transpile(value)
            }

            "HashMap" | "BTreeMap" => {
                let arguments = segment.type_arguments()?;

                if arguments.len() != 2 {
                    return Err(format!("{rust_name} requires exactly two type arguments").into());
                }

                let key = self.transpile(arguments[0])?;

                if key.expression() != "string" {
                    return Err(format!(
                        "{rust_name} with non-string keys requires an explicit TypeScript mapping"
                    )
                    .into());
                }

                let value = self.transpile(arguments[1])?;

                Ok(TypeScriptType::named("Map", vec![key, value]))
            }

            "HashSet" | "BTreeSet" => {
                let value = segment.single_type_argument()?;
                let value = self.transpile(value)?;

                let compatible = matches!(value.expression(), "string" | "boolean")
                    || value.declarations().iter().any(|declaration| {
                        declaration.is_integer()
                            && declaration.typescript_name() == value.expression()
                    });

                if !compatible {
                    return Err(format!(
                        "{rust_name} element equality requires an explicit TypeScript mapping"
                    )
                    .into());
                }

                Ok(TypeScriptType::named("Set", vec![value]))
            }

            "Result" => {
                let arguments = segment.type_arguments()?;

                if arguments.len() != 2 {
                    return Err("Result requires exactly two type arguments".into());
                }

                let ok = self.transpile(arguments[0])?;

                let error = self.transpile(arguments[1])?;

                Ok(RustResultTs::of(ok, error))
            }

            "Value" if resolved_path == "serde_json::Value" => Ok(TypeScriptType::raw("unknown")),

            _ if single => self.named(rust_name, segment),

            _ => Err(format!("unsupported standard Rust type: {resolved_path}").into()),
        }
    }
}
