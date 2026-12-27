use std::error::Error;

use syn::{Attribute, LitStr};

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

    pub(crate) fn serialized_name(
        &self,
        rust_name: &str,
        inherited_rename_all: Option<&str>,
    ) -> Result<String, Box<dyn Error>> {
        if let Some(rename) = &self.rename {
            return Ok(rename.clone());
        }

        match inherited_rename_all {
            Some(rule) => rust_name.renamed(rule),
            None => Ok(rust_name.to_owned()),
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

pub(crate) trait SerdeRenaming {
    fn renamed(&self, rule: &str) -> Result<String, Box<dyn Error>>;

    fn capitalized(&self) -> String;

    fn words(&self) -> Vec<String>;
}

impl SerdeRenaming for str {
    fn renamed(&self, rule: &str) -> Result<String, Box<dyn Error>> {
        let words = self.words();

        let renamed = match rule {
            "lowercase" => words.concat(),
            "UPPERCASE" => words.concat().to_uppercase(),

            "PascalCase" => words
                .iter()
                .map(|word| word.capitalized())
                .collect::<String>(),

            "camelCase" => {
                let mut iterator = words.iter();
                let mut output = iterator.next().cloned().unwrap_or_default();

                for word in iterator {
                    output.push_str(&word.capitalized());
                }

                output
            }

            "snake_case" => words.join("_"),

            "SCREAMING_SNAKE_CASE" => words.join("_").to_uppercase(),

            "kebab-case" => words.join("-"),

            "SCREAMING-KEBAB-CASE" => words.join("-").to_uppercase(),

            _ => {
                return Err(format!("unsupported serde rename_all rule: {rule}").into());
            }
        };

        Ok(renamed)
    }

    fn capitalized(&self) -> String {
        let mut characters = self.chars();

        match characters.next() {
            Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
            None => String::new(),
        }
    }

    fn words(&self) -> Vec<String> {
        let characters = self.chars().collect::<Vec<_>>();
        let mut words = Vec::new();
        let mut current = String::new();

        for (index, character) in characters.iter().copied().enumerate() {
            if character == '_' || character == '-' {
                if !current.is_empty() {
                    words.push(current.to_lowercase());
                    current.clear();
                }

                continue;
            }

            let previous = index
                .checked_sub(1)
                .and_then(|previous| characters.get(previous))
                .copied();

            let next = characters.get(index + 1).copied();

            let boundary = character.is_uppercase()
                && !current.is_empty()
                && (previous
                    .map(|value| value.is_lowercase() || value.is_numeric())
                    .unwrap_or(false)
                    || (previous.map(|value| value.is_uppercase()).unwrap_or(false)
                        && next.map(|value| value.is_lowercase()).unwrap_or(false)));

            if boundary {
                words.push(current.to_lowercase());
                current.clear();
            }

            current.push(character);
        }

        if !current.is_empty() {
            words.push(current.to_lowercase());
        }

        words
    }
}
