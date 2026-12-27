use std::error::Error;

use syn::ItemStruct;

use crate::ecosystem_rust::{RustInteger, SynTypeReading};

/* The static default() of a class generated from #[derive(Default)]. */
pub(crate) struct TypeScriptDefaultMethod<'a> {
    structure: &'a ItemStruct,
    owner: &'a str,
}

impl<'a> TypeScriptDefaultMethod<'a> {
    pub(crate) fn new(structure: &'a ItemStruct, owner: &'a str) -> Self {
        Self { structure, owner }
    }

    pub(crate) fn render(&self) -> Result<String, Box<dyn Error>> {
        let owner = self.owner;

        let mut fields = Vec::new();

        for field in &self.structure.fields {
            let name = field
                .ident
                .as_ref()
                .ok_or("Default for tuple structures is not supported yet")?;

            let ty = syn::Type::type_name(&field.ty).ok_or("cannot resolve Default field type")?;

            let value = match ty.as_str() {
                "Vec" => "[]".to_owned(),

                "BTreeMap" | "HashMap" => "new Map()".to_owned(),

                "String" => "\"\"".to_owned(),

                "bool" => "false".to_owned(),

                "Option" => "null".to_owned(),

                "f64" => "0".to_owned(),

                name if RustInteger::parse(name).is_some() => {
                    if RustInteger::parse(name).is_some_and(RustInteger::is_bigint) {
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
}
