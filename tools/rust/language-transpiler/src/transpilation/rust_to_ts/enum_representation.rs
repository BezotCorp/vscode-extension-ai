use std::{collections::BTreeSet, error::Error};

use syn::{Fields, ItemEnum, Variant};

use crate::{ecosystem_ecmascript::TypeScriptText, ecosystem_rust::SerdeAttributes};

/* How the values of one Rust enum are written, matching its declared type. */
pub(crate) struct EnumRepresentation<'a> {
    enumeration: &'a ItemEnum,
    attributes: SerdeAttributes,
}

impl<'a> EnumRepresentation<'a> {
    pub(crate) fn new(enumeration: &'a ItemEnum) -> Result<Self, Box<dyn Error>> {
        let representation = Self {
            enumeration,
            attributes: SerdeAttributes::parse(&enumeration.attrs)?,
        };

        representation.validate_names()?;

        Ok(representation)
    }

    /* Private enums are never declared, so their names are checked here. */
    fn validate_names(&self) -> Result<(), Box<dyn Error>> {
        if self.attributes.untagged() {
            return Ok(());
        }

        let mut names = BTreeSet::new();

        for variant in &self.enumeration.variants {
            if SerdeAttributes::parse(&variant.attrs)?.skipped() {
                continue;
            }

            let name = self.serialized_name(variant)?;

            if !names.insert(name.clone()) {
                return Err(format!("duplicate serialized enum variant: {name}").into());
            }
        }

        Ok(())
    }

    pub(crate) fn variant(&self, name: &str) -> Result<&'a Variant, Box<dyn Error>> {
        self.enumeration
            .variants
            .iter()
            .find(|variant| variant.ident == name)
            .ok_or_else(|| format!("unknown enum variant: {name}").into())
    }

    fn serialized_name(&self, variant: &Variant) -> Result<String, Box<dyn Error>> {
        let attributes = SerdeAttributes::parse(&variant.attrs)?;

        if attributes.skipped() {
            return Err(format!(
                "skipped variant {}::{} has no TypeScript representation",
                self.enumeration.ident, variant.ident,
            )
            .into());
        }

        attributes.serialized_variant_name(&variant.ident.to_string(), self.attributes.rename_all())
    }

    pub(crate) fn unit(&self, variant: &Variant) -> Result<String, Box<dyn Error>> {
        let name = self.serialized_name(variant)?.typescript_string_literal();

        Ok(if self.attributes.untagged() {
            "null".to_owned()
        } else if let Some(tag) = self.attributes.tag() {
            format!("{{ {}: {name} }}", tag.typescript_property_name())
        } else {
            name
        })
    }

    pub(crate) fn tuple(
        &self,
        variant: &Variant,
        arguments: &[String],
    ) -> Result<String, Box<dyn Error>> {
        if self.attributes.tag().is_some() && self.attributes.content().is_none() {
            return Err("internally tagged tuple variants are not supported".into());
        }

        let payload = match arguments {
            [value] => value.clone(),
            values => format!("[{}]", values.join(", ")),
        };

        self.wrap(variant, payload)
    }

    /* `fields` pairs each Rust field name with its value. */
    pub(crate) fn structure(
        &self,
        variant: &Variant,
        fields: &[(String, String)],
    ) -> Result<String, Box<dyn Error>> {
        let attributes = SerdeAttributes::parse(&variant.attrs)?;
        let rename_all = attributes
            .rename_all()
            .or(self.attributes.rename_all_fields());

        let mut members = Vec::new();
        let mut names = BTreeSet::new();

        if let Some(tag) = self.attributes.tag()
            && self.attributes.content().is_none()
        {
            names.insert(tag.to_owned());
        }

        for (name, value) in fields {
            let field = variant
                .fields
                .iter()
                .find(|field| field.ident.as_ref().is_some_and(|ident| ident == name))
                .ok_or_else(|| format!("unknown enum variant field: {name}"))?;

            let field = SerdeAttributes::parse(&field.attrs)?;

            if field.skipped() {
                return Err(format!("skipped variant field {name} cannot be constructed").into());
            }

            let serialized = field.serialized_field_name(name, rename_all)?;

            if !names.insert(serialized.clone()) {
                return Err(format!("duplicate serialized field: {serialized}").into());
            }

            members.push(format!(
                "{}: {value}",
                serialized.typescript_property_name()
            ));
        }

        if let Some(tag) = self.attributes.tag()
            && self.attributes.content().is_none()
        {
            let name = self.serialized_name(variant)?.typescript_string_literal();

            members.insert(0, format!("{}: {name}", tag.typescript_property_name()));

            return Ok(format!("{{ {} }}", members.join(", ")));
        }

        self.wrap(variant, format!("{{ {} }}", members.join(", ")))
    }

    fn wrap(&self, variant: &Variant, payload: String) -> Result<String, Box<dyn Error>> {
        let name = self.serialized_name(variant)?;

        Ok(if self.attributes.untagged() {
            payload
        } else if let (Some(tag), Some(content)) =
            (self.attributes.tag(), self.attributes.content())
        {
            format!(
                "{{ {}: {}, {}: {payload} }}",
                tag.typescript_property_name(),
                name.typescript_string_literal(),
                content.typescript_property_name(),
            )
        } else {
            format!("{{ {}: {payload} }}", name.typescript_property_name())
        })
    }

    pub(crate) fn condition(
        &self,
        variant: &Variant,
        value: &str,
    ) -> Result<String, Box<dyn Error>> {
        if self.attributes.untagged() {
            return Err("untagged enum variants cannot be told apart".into());
        }

        let name = self.serialized_name(variant)?.typescript_string_literal();

        Ok(if let Some(tag) = self.attributes.tag() {
            format!("{value}[{}] === {name}", tag.typescript_string_literal())
        } else if matches!(variant.fields, Fields::Unit) {
            format!("{value} === {name}")
        } else {
            format!("typeof {value} === \"object\" && {value} !== null && {name} in {value}")
        })
    }

    /* The expression that reads the single field of a matched tuple variant. */
    pub(crate) fn payload(&self, variant: &Variant, value: &str) -> Result<String, Box<dyn Error>> {
        let name = self.serialized_name(variant)?;

        if let Some(content) = self.attributes.content() {
            return Ok(format!("{value}[{}]", content.typescript_string_literal()));
        }

        if self.attributes.tag().is_some() {
            return Err("internally tagged tuple variants are not supported".into());
        }

        Ok(if name.is_typescript_identifier() {
            format!("{value}.{name}")
        } else {
            format!("{value}[{}]", name.typescript_string_literal())
        })
    }
}
