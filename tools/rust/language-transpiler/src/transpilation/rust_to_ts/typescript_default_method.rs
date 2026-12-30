use std::{collections::BTreeSet, error::Error};

use syn::{Item, ItemStruct, Type};

use crate::{
    ecosystem_ecmascript::TypeScriptType,
    ecosystem_rust::{RustIdentifier, SynTypeReading},
    language_mappings::RustTypeTranspiledIntoTs,
    transpilation::TypeTranspiler,
};

pub(crate) struct TypeScriptDefaultMethod<'a> {
    structure: &'a ItemStruct,
    owner: &'a str,
    semantic_items: &'a [Item],
    transpiler: &'a TypeTranspiler<'a>,
}

impl<'a> TypeScriptDefaultMethod<'a> {
    pub(crate) fn new(
        structure: &'a ItemStruct,
        owner: &'a str,
        semantic_items: &'a [Item],
        transpiler: &'a TypeTranspiler<'a>,
    ) -> Self {
        Self {
            structure,
            owner,
            semantic_items,
            transpiler,
        }
    }

    fn value(
        &self,
        ty: &Type,
        active: &mut BTreeSet<String>,
        types: &mut Vec<TypeScriptType<RustTypeTranspiledIntoTs>>,
    ) -> Result<String, Box<dyn Error>> {
        let name = ty.type_name().ok_or("cannot resolve Default field type")?;

        if let Some(alias) = self.semantic_items.iter().find_map(|item| match item {
            Item::Type(alias) if alias.ident == name.as_str() => Some(alias),
            _ => None,
        }) {
            if !alias.generics.params.is_empty() {
                return Err(
                    format!("generic alias {name} requires substitution for Default").into(),
                );
            }

            if !active.insert(name.clone()) {
                return Err(format!("cyclic Default type alias: {name}").into());
            }

            let result = self.value(&alias.ty, active, types);

            active.remove(&name);

            return result;
        }

        let generated = self.transpiler.transpile(ty)?;

        types.push(generated.clone());

        match generated.expression() {
            "string" => return Ok("\"\"".to_owned()),
            "boolean" => return Ok("false".to_owned()),
            "number" => return Ok("0".to_owned()),
            _ => {}
        }

        if let Some(declaration) = generated
            .declarations()
            .iter()
            .find(|declaration| declaration.typescript_name() == generated.expression())
        {
            let constructor = declaration.typescript_constructor_name();

            if declaration.is_integer() {
                return Ok(format!("\u{1}{constructor}\u{1}.fromInteger(0n)"));
            }

            if constructor == "f32" {
                return Ok("\u{1}f32\u{1}(0)".to_owned());
            }
        }

        if self.semantic_items.iter().any(|item| match item {
            Item::Struct(item) => item.ident == name.as_str(),
            Item::Enum(item) => item.ident == name.as_str(),
            _ => false,
        }) {
            return Err(format!("unsupported derived Default type: {name}").into());
        }

        match name.as_str() {
            "Vec" => Ok("[]".to_owned()),

            "HashMap" | "BTreeMap" => Ok("new Map()".to_owned()),

            "HashSet" | "BTreeSet" => Ok("new Set()".to_owned()),

            "Option" => Ok("null".to_owned()),

            _ => Err(format!("unsupported derived Default type: {name}").into()),
        }
    }

    pub(crate) fn render(
        &self,
        types: &mut Vec<TypeScriptType<RustTypeTranspiledIntoTs>>,
    ) -> Result<String, Box<dyn Error>> {
        let owner = self.owner;

        let mut fields = Vec::new();

        for field in &self.structure.fields {
            let identifier = field
                .ident
                .as_ref()
                .ok_or("Default for tuple structures is not supported yet")?;

            let identifier_name = identifier.to_string();
            let name = identifier_name.as_str().source_name();

            let value = self
                .value(&field.ty, &mut BTreeSet::new(), types)
                .map_err(|error| {
                    format!("unsupported derived Default field: {owner}::{identifier}: {error}")
                })?;

            fields.push(format!("{name}: {value}"));
        }

        let constructor = if fields.is_empty() {
            format!("new \u{1}{owner}\u{1}()")
        } else {
            format!("new \u{1}{owner}\u{1}({{ {} }})", fields.join(", "))
        };

        Ok(format!(
            "  public static default(): {owner} {{\n    return {constructor};\n  }}\n\n"
        ))
    }
}
