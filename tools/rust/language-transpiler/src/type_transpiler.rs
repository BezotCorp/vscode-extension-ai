use std::{collections::BTreeSet, error::Error};

use syn::{Expr, GenericArgument, Lit, PathArguments, PathSegment, Type};

use crate::{
    runtime_type_transpiler::RuntimeTypeTranspiler, rust_source_context::RustSourceContext,
    rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs, typescript_runtime::TypeScriptRuntime,
    typescript_type::TypeScriptType,
};

pub(crate) struct TypeTranspiler;

impl TypeTranspiler {
    pub(crate) fn transpile(
        rust_type: &Type,
        generic_parameters: &BTreeSet<String>,
        context: &RustSourceContext,
        runtime: TypeScriptRuntime,
    ) -> Result<TypeScriptType, Box<dyn Error>> {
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

                let resolved_path = context.resolve_type_path(&path.path);

                Self::transpile_path(
                    segment,
                    &resolved_path,
                    generic_parameters,
                    context,
                    runtime,
                )
            }

            Type::Reference(reference) => {
                Self::transpile(&reference.elem, generic_parameters, context, runtime)
            }

            Type::Paren(parenthesized) => {
                Self::transpile(&parenthesized.elem, generic_parameters, context, runtime)
            }

            Type::Group(group) => {
                Self::transpile(&group.elem, generic_parameters, context, runtime)
            }

            Type::Slice(slice) => {
                let value = Self::transpile(&slice.elem, generic_parameters, context, runtime)?;

                Ok(TypeScriptType::array(value))
            }

            Type::Array(array) => {
                let value = Self::transpile(&array.elem, generic_parameters, context, runtime)?;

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
                    .map(|value| Self::transpile(value, generic_parameters, context, runtime))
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
        segment: &PathSegment,
        resolved_path: &str,
        generic_parameters: &BTreeSet<String>,
        context: &RustSourceContext,
        runtime: TypeScriptRuntime,
    ) -> Result<TypeScriptType, Box<dyn Error>> {
        let rust_name = segment.ident.to_string();

        if generic_parameters.contains(&rust_name) {
            return Ok(TypeScriptType::raw(rust_name));
        }

        if let Some(strict_type) = RustTypeTranspiledIntoTs::from_rust_ident(&rust_name) {
            return Ok(TypeScriptType::strict(strict_type));
        }

        if let Some(strict_type) = RustTypeTranspiledIntoTs::from_rust_path(resolved_path) {
            return Ok(TypeScriptType::strict(strict_type));
        }

        if let Some(result) = RuntimeTypeTranspiler::transpile(resolved_path, runtime) {
            return result;
        }

        match rust_name.as_str() {
            "bool" => Ok(TypeScriptType::raw("boolean")),

            "String" | "str" => Ok(TypeScriptType::raw("string")),

            "f64" => Ok(TypeScriptType::raw("number")),

            "Option" => {
                let value = Self::single_type_argument(segment)?;

                Ok(TypeScriptType::nullable(Self::transpile(
                    value,
                    generic_parameters,
                    context,
                    runtime,
                )?))
            }

            "Vec" => {
                let value = Self::single_type_argument(segment)?;

                Ok(TypeScriptType::array(Self::transpile(
                    value,
                    generic_parameters,
                    context,
                    runtime,
                )?))
            }

            "Box" | "Rc" | "Arc" => {
                let value = Self::single_type_argument(segment)?;

                Self::transpile(value, generic_parameters, context, runtime)
            }

            "Cow" => {
                let arguments = Self::type_arguments(segment)?;

                let value = arguments.last().ok_or("Cow requires a value type")?;

                Self::transpile(value, generic_parameters, context, runtime)
            }

            "HashMap" | "BTreeMap" => {
                let arguments = Self::type_arguments(segment)?;

                if arguments.len() != 2 {
                    return Err(format!("{rust_name} requires exactly two type arguments").into());
                }

                let key = Self::transpile(arguments[0], generic_parameters, context, runtime)?;

                if key.expression() != "string" {
                    return Err(format!(
                        "{rust_name} with non-string keys requires an explicit TypeScript mapping"
                    )
                    .into());
                }

                let value = Self::transpile(arguments[1], generic_parameters, context, runtime)?;

                Ok(TypeScriptType::named("Map", vec![key, value]))
            }

            "HashSet" | "BTreeSet" => {
                let value = Self::single_type_argument(segment)?;

                let value = Self::transpile(value, generic_parameters, context, runtime)?;

                Ok(TypeScriptType::named("Set", vec![value]))
            }

            "Result" => {
                let arguments = Self::type_arguments(segment)?;

                if arguments.len() != 2 {
                    return Err("Result requires exactly two type arguments".into());
                }

                let ok = Self::transpile(arguments[0], generic_parameters, context, runtime)?;

                let error = Self::transpile(arguments[1], generic_parameters, context, runtime)?;

                Ok(
                    crate::typescript_rust_runtime::TypeScriptRustRuntime::type_reference(
                        ok, error,
                    ),
                )
            }

            "Value" => Ok(TypeScriptType::raw("unknown")),

            _ => {
                let arguments = Self::type_arguments(segment)?
                    .into_iter()
                    .map(|argument| Self::transpile(argument, generic_parameters, context, runtime))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(TypeScriptType::named(rust_name, arguments))
            }
        }
    }

    fn single_type_argument(segment: &PathSegment) -> Result<&Type, Box<dyn Error>> {
        let arguments = Self::type_arguments(segment)?;

        if arguments.len() != 1 {
            return Err(format!("{} requires exactly one type argument", segment.ident,).into());
        }

        Ok(arguments[0])
    }

    fn type_arguments(segment: &PathSegment) -> Result<Vec<&Type>, Box<dyn Error>> {
        match &segment.arguments {
            PathArguments::None => Ok(Vec::new()),

            PathArguments::AngleBracketed(arguments) => {
                let mut types = Vec::new();

                for argument in &arguments.args {
                    match argument {
                        GenericArgument::Lifetime(_) => {}

                        GenericArgument::Type(value) => {
                            types.push(value);
                        }

                        GenericArgument::Const(_) => {
                            return Err(format!(
                                "const generic arguments on {} are not supported yet",
                                segment.ident,
                            )
                            .into());
                        }

                        GenericArgument::AssocType(_)
                        | GenericArgument::AssocConst(_)
                        | GenericArgument::Constraint(_) => {
                            return Err(format!(
                                "associated generic arguments on {} are not supported yet",
                                segment.ident,
                            )
                            .into());
                        }

                        _ => {
                            return Err(
                                format!("unknown generic argument on {}", segment.ident,).into()
                            );
                        }
                    }
                }

                Ok(types)
            }

            PathArguments::Parenthesized(_) => Err(format!(
                "parenthesized generic arguments on {} are not supported",
                segment.ident,
            )
            .into()),
        }
    }
}
