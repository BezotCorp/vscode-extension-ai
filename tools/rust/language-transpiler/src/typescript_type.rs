use std::collections::{BTreeMap, BTreeSet};

use crate::rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs;

#[derive(Clone, Debug)]
pub(crate) struct TypeScriptType {
    expression: String,
    strict_types: BTreeSet<RustTypeTranspiledIntoTs>,
    named_types: BTreeSet<String>,
    external_imports: BTreeMap<String, BTreeSet<String>>,
}

impl TypeScriptType {
    pub(crate) fn raw(expression: impl Into<String>) -> Self {
        Self {
            expression: expression.into(),
            strict_types: BTreeSet::new(),
            named_types: BTreeSet::new(),
            external_imports: BTreeMap::new(),
        }
    }

    pub(crate) fn strict(strict_type: RustTypeTranspiledIntoTs) -> Self {
        let mut strict_types = BTreeSet::new();
        strict_types.insert(strict_type);

        Self {
            expression: strict_type.typescript_name().to_owned(),
            strict_types,
            named_types: BTreeSet::new(),
            external_imports: BTreeMap::new(),
        }
    }

    pub(crate) fn external(
        module: impl Into<String>,
        import: impl Into<String>,
        expression: impl Into<String>,
    ) -> Self {
        let module = module.into();
        let import = import.into();

        let mut external_imports = BTreeMap::new();
        external_imports
            .entry(module)
            .or_insert_with(BTreeSet::new)
            .insert(import);

        Self {
            expression: expression.into(),
            strict_types: BTreeSet::new(),
            named_types: BTreeSet::new(),
            external_imports,
        }
    }

    pub(crate) fn named(name: impl Into<String>, arguments: Vec<Self>) -> Self {
        let name = name.into();

        let expression = if arguments.is_empty() {
            name.clone()
        } else {
            format!(
                "{}<{}>",
                name,
                arguments
                    .iter()
                    .map(|argument| { argument.expression.as_str() })
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };

        let mut result = Self::combine(expression, arguments);

        result.named_types.insert(name);
        result
    }

    pub(crate) fn array(value: Self) -> Self {
        let expression = format!("Array<{}>", value.expression);

        Self::combine(expression, vec![value])
    }

    pub(crate) fn nullable(value: Self) -> Self {
        let expression = format!("{} | null", value.expression);

        Self::combine(expression, vec![value])
    }

    pub(crate) fn tuple(values: Vec<Self>) -> Self {
        let expression = format!(
            "[{}]",
            values
                .iter()
                .map(|value| value.expression.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );

        Self::combine(expression, values)
    }

    pub(crate) fn union(values: Vec<Self>) -> Self {
        let expression = values
            .iter()
            .map(|value| value.expression.as_str())
            .collect::<Vec<_>>()
            .join(" | ");

        Self::combine(expression, values)
    }

    pub(crate) fn object(fields: Vec<(String, Self)>) -> Self {
        let expression = if fields.is_empty() {
            "object".to_owned()
        } else {
            format!(
                "{{ {} }}",
                fields
                    .iter()
                    .map(|(name, value)| { format!("{name}: {}", value.expression,) })
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        };

        Self::combine(
            expression,
            fields.into_iter().map(|(_, value)| value).collect(),
        )
    }

    pub(crate) fn intersection(left: Self, right: Self) -> Self {
        let expression = format!("({}) & ({})", left.expression, right.expression,);

        Self::combine(expression, vec![left, right])
    }

    pub(crate) fn record(value: Self) -> Self {
        let expression = format!("Record<string, {}>", value.expression,);

        Self::combine(expression, vec![value])
    }

    pub(crate) fn expression(&self) -> &str {
        &self.expression
    }

    pub(crate) fn strict_types(&self) -> &BTreeSet<RustTypeTranspiledIntoTs> {
        &self.strict_types
    }

    pub(crate) fn named_types(&self) -> &BTreeSet<String> {
        &self.named_types
    }

    pub(crate) fn external_imports(&self) -> &BTreeMap<String, BTreeSet<String>> {
        &self.external_imports
    }

    pub(crate) fn remove_named_type(&mut self, name: &str) {
        self.named_types.remove(name);
    }

    pub(crate) fn replace_named_type(&mut self, from: &str, to: &str) {
        if !self.named_types.remove(from) {
            return;
        }

        self.expression = Self::replace_identifier(&self.expression, from, to);

        if from != to {
            self.named_types.insert(to.to_owned());
        }
    }

    fn replace_identifier(source: &str, from: &str, to: &str) -> String {
        let mut output = String::new();
        let mut identifier = String::new();

        let flush = |identifier: &mut String, output: &mut String| {
            if identifier == from {
                output.push_str(to);
            } else {
                output.push_str(identifier);
            }

            identifier.clear();
        };

        for character in source.chars() {
            if character == '_' || character == '$' || character.is_alphanumeric() {
                identifier.push(character);
            } else {
                flush(&mut identifier, &mut output);
                output.push(character);
            }
        }

        flush(&mut identifier, &mut output);

        output
    }

    fn combine(expression: String, values: Vec<Self>) -> Self {
        let mut strict_types = BTreeSet::new();
        let mut named_types = BTreeSet::new();
        let mut external_imports: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for value in values {
            strict_types.extend(value.strict_types);
            named_types.extend(value.named_types);

            for (module, imports) in value.external_imports {
                external_imports.entry(module).or_default().extend(imports);
            }
        }

        Self {
            expression,
            strict_types,
            named_types,
            external_imports,
        }
    }
}
