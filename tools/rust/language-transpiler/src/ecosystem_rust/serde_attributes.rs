use std::error::Error;

use syn::{Attribute, LitStr, Path, Token, punctuated::Punctuated};

#[derive(Clone, Debug, Default)]
pub(crate) struct SerdeAttributes {
    rename: Option<String>,
    rename_all: Option<String>,
    rename_all_fields: Option<String>,
    tag: Option<String>,
    content: Option<String>,
    untagged: bool,
    skip: bool,
    skip_serializing: bool,
    flatten: bool,
}

impl SerdeAttributes {
    pub(crate) fn parse(attributes: &[Attribute]) -> Result<Self, Box<dyn Error>> {
        let mut result = Self::default();

        for attribute in attributes {
            if !attribute.path().is_ident("serde") {
                continue;
            }

            attribute.parse_nested_meta(|meta| {
                if meta.path.is_ident("rename") {
                    let value: LitStr = meta.value()?.parse()?;
                    result.rename = Some(value.value());
                    return Ok(());
                }

                if meta.path.is_ident("rename_all") {
                    let value: LitStr = meta.value()?.parse()?;
                    result.rename_all = Some(value.value());
                    return Ok(());
                }

                if meta.path.is_ident("rename_all_fields") {
                    let value: LitStr = meta.value()?.parse()?;
                    result.rename_all_fields = Some(value.value());
                    return Ok(());
                }

                if meta.path.is_ident("tag") {
                    let value: LitStr = meta.value()?.parse()?;
                    result.tag = Some(value.value());
                    return Ok(());
                }

                if meta.path.is_ident("content") {
                    let value: LitStr = meta.value()?.parse()?;
                    result.content = Some(value.value());
                    return Ok(());
                }

                if meta.path.is_ident("untagged") {
                    result.untagged = true;
                    return Ok(());
                }

                if meta.path.is_ident("skip") {
                    result.skip = true;
                    return Ok(());
                }

                if meta.path.is_ident("skip_serializing") {
                    result.skip_serializing = true;
                    return Ok(());
                }

                if meta.path.is_ident("flatten") {
                    result.flatten = true;
                    return Ok(());
                }

                Err(meta.error("serde attribute is not supported by language-transpiler yet"))
            })?;
        }

        Ok(result)
    }

    pub(crate) fn has_serialized_representation(attributes: &[Attribute]) -> bool {
        attributes.iter().any(|attribute| {
            attribute.path().is_ident("serde")
                || (attribute.path().is_ident("derive")
                    && attribute
                        .parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)
                        .is_ok_and(|derives| {
                            derives.iter().any(|derive| {
                                derive.segments.last().is_some_and(|segment| {
                                    matches!(
                                        segment.ident.to_string().as_str(),
                                        "Serialize" | "Deserialize"
                                    )
                                })
                            })
                        }))
        })
    }

    pub(crate) fn serialized_field_name(
        &self,
        rust_name: &str,
        inherited_rename_all: Option<&str>,
    ) -> Result<String, Box<dyn Error>> {
        if let Some(rename) = &self.rename {
            return Ok(rename.clone());
        }

        let name = rust_name.strip_prefix("r#").unwrap_or(rust_name);

        match inherited_rename_all {
            Some(rule) => name.renamed_field(rule),
            None => Ok(name.to_owned()),
        }
    }

    pub(crate) fn serialized_variant_name(
        &self,
        rust_name: &str,
        inherited_rename_all: Option<&str>,
    ) -> Result<String, Box<dyn Error>> {
        if let Some(rename) = &self.rename {
            return Ok(rename.clone());
        }

        let name = rust_name.strip_prefix("r#").unwrap_or(rust_name);

        match inherited_rename_all {
            Some(rule) => name.renamed_variant(rule),
            None => Ok(name.to_owned()),
        }
    }

    pub(crate) fn rename_all(&self) -> Option<&str> {
        self.rename_all.as_deref()
    }

    pub(crate) fn rename_all_fields(&self) -> Option<&str> {
        self.rename_all_fields.as_deref()
    }

    pub(crate) fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }

    pub(crate) fn content(&self) -> Option<&str> {
        self.content.as_deref()
    }

    pub(crate) fn untagged(&self) -> bool {
        self.untagged
    }

    pub(crate) fn skipped(&self) -> bool {
        self.skip || self.skip_serializing
    }

    pub(crate) fn flatten(&self) -> bool {
        self.flatten
    }
}

trait SerdeRenaming {
    fn renamed_field(&self, rule: &str) -> Result<String, Box<dyn Error>>;

    fn renamed_variant(&self, rule: &str) -> Result<String, Box<dyn Error>>;

    fn lowercase_initial(&self) -> String;

    fn field_pascal_case(&self) -> String;

    fn variant_snake_case(&self) -> String;
}

impl SerdeRenaming for str {
    fn renamed_field(&self, rule: &str) -> Result<String, Box<dyn Error>> {
        let renamed = match rule {
            "lowercase" | "snake_case" => self.to_owned(),

            "UPPERCASE" | "SCREAMING_SNAKE_CASE" => self.to_ascii_uppercase(),

            "PascalCase" => self.field_pascal_case(),

            "camelCase" => self.field_pascal_case().lowercase_initial(),

            "kebab-case" => self.replace('_', "-"),

            "SCREAMING-KEBAB-CASE" => self.to_ascii_uppercase().replace('_', "-"),

            _ => {
                return Err(format!("unsupported serde rename_all rule: {rule}").into());
            }
        };

        Ok(renamed)
    }

    fn renamed_variant(&self, rule: &str) -> Result<String, Box<dyn Error>> {
        let renamed = match rule {
            "PascalCase" => self.to_owned(),

            "lowercase" => self.to_ascii_lowercase(),

            "UPPERCASE" => self.to_ascii_uppercase(),

            "camelCase" => self.lowercase_initial(),

            "snake_case" => self.variant_snake_case(),

            "SCREAMING_SNAKE_CASE" => self.variant_snake_case().to_ascii_uppercase(),

            "kebab-case" => self.variant_snake_case().replace('_', "-"),

            "SCREAMING-KEBAB-CASE" => self
                .variant_snake_case()
                .to_ascii_uppercase()
                .replace('_', "-"),

            _ => {
                return Err(format!("unsupported serde rename_all rule: {rule}").into());
            }
        };

        Ok(renamed)
    }

    fn lowercase_initial(&self) -> String {
        let mut characters = self.chars();

        match characters.next() {
            Some(first) => first.to_ascii_lowercase().to_string() + characters.as_str(),
            None => String::new(),
        }
    }

    fn field_pascal_case(&self) -> String {
        let mut output = String::new();
        let mut capitalize = true;

        for character in self.chars() {
            if character == '_' {
                capitalize = true;
            } else if capitalize {
                output.push(character.to_ascii_uppercase());
                capitalize = false;
            } else {
                output.push(character);
            }
        }

        output
    }

    fn variant_snake_case(&self) -> String {
        let mut output = String::new();

        for (index, character) in self.char_indices() {
            if index != 0 && character.is_uppercase() {
                output.push('_');
            }

            output.push(character.to_ascii_lowercase());
        }

        output
    }
}
