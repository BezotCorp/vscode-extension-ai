use std::error::Error;

use syn::{Expr, Lit, PathSegment, Type};

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeScriptType},
    ecosystem_rust::{PathSegmentArguments, RustSourceContext},
    language_mappings::{RuntimeTypeTranspiler, RustResultTs, RustTypeTranspiledIntoTs},
};

pub(crate) struct TypeTranspiler<'a> {
    generic_parameters: &'a [String],
    context: &'a RustSourceContext,
    environment: Option<JsEnvironment>,
}

impl<'a> TypeTranspiler<'a> {
    pub(crate) fn new(
        generic_parameters: &'a [String],
        context: &'a RustSourceContext,
        environment: Option<JsEnvironment>,
    ) -> Self {
        Self {
            generic_parameters,
            context,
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

                let segment = path
                    .path
                    .segments
                    .last()
                    .ok_or("Rust type path has no segment")?;

                let resolved_path = self.context.resolve_type_path(&path.path);

                self.transpile_path(segment, &resolved_path)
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

    fn transpile_path(
        &self,
        segment: &PathSegment,
        resolved_path: &str,
    ) -> Result<TypeScriptType<RustTypeTranspiledIntoTs>, Box<dyn Error>> {
        let rust_name = segment.ident.to_string();

        if self.generic_parameters.contains(&rust_name) {
            return Ok(TypeScriptType::raw(rust_name));
        }

        if let Some(strict_type) = RustTypeTranspiledIntoTs::from_rust_ident(&rust_name) {
            return Ok(strict_type.typescript_type());
        }

        if let Some(strict_type) = RustTypeTranspiledIntoTs::from_rust_path(resolved_path) {
            return Ok(strict_type.typescript_type());
        }

        if let Some(result) = RuntimeTypeTranspiler::new(self.environment).transpile(resolved_path)
        {
            return result;
        }

        match rust_name.as_str() {
            "bool" => Ok(TypeScriptType::raw("boolean")),

            "String" | "str" => Ok(TypeScriptType::raw("string")),

            "f64" => Ok(TypeScriptType::raw("number")),

            "Option" => {
                let value = segment.single_type_argument()?;
                let mapped = self.transpile(value)?;

                if mapped.expression() == "null" || mapped.expression().ends_with(" | null") {
                    return Err(
                        "Option payload cannot share the null representation of None".into(),
                    );
                }

                Ok(TypeScriptType::nullable(mapped))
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

            "Value" => Ok(TypeScriptType::raw("unknown")),

            _ => {
                let arguments = segment
                    .type_arguments()?
                    .into_iter()
                    .map(|argument| self.transpile(argument))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(TypeScriptType::named(rust_name, arguments))
            }
        }
    }
}
