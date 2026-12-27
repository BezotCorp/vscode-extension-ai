use std::collections::{BTreeMap, BTreeSet};

use crate::ecosystem_ecmascript::TypeScriptText;

#[derive(Clone, Debug)]
pub(crate) struct TypeScriptType<D> {
    expression: String,
    declarations: BTreeSet<D>,
    named_types: BTreeSet<String>,
    external_imports: BTreeMap<String, BTreeSet<String>>,
}

impl<D: Ord> TypeScriptType<D> {
    pub(crate) fn raw(expression: impl Into<String>) -> Self {
        Self {
            expression: expression.into(),
            declarations: BTreeSet::new(),
            named_types: BTreeSet::new(),
            external_imports: BTreeMap::new(),
        }
    }

    /*
     * A name the generated package has to declare. D identifies that
     * declaration for whoever writes it.
     */
    pub(crate) fn declared(name: impl Into<String>, declaration: D) -> Self {
        let mut declared = Self::raw(name);
        declared.declarations.insert(declaration);
        declared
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
            declarations: BTreeSet::new(),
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

    pub(crate) fn external_named(
        module: impl Into<String>,
        name: impl Into<String>,
        arguments: Vec<Self>,
    ) -> Self {
        let name = name.into();
        let mut result = Self::named(name.clone(), arguments);

        result.remove_named_type(&name);

        result
            .external_imports
            .entry(module.into())
            .or_default()
            .insert(name);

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

    pub(crate) fn expression(&self) -> &str {
        &self.expression
    }

    pub(crate) fn declarations(&self) -> &BTreeSet<D> {
        &self.declarations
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

        self.expression = self.expression.replace_identifier(from, to);

        if from != to {
            self.named_types.insert(to.to_owned());
        }
    }

    fn combine(expression: String, values: Vec<Self>) -> Self {
        let mut declarations = BTreeSet::new();
        let mut named_types = BTreeSet::new();
        let mut external_imports: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for value in values {
            declarations.extend(value.declarations);
            named_types.extend(value.named_types);

            for (module, imports) in value.external_imports {
                external_imports.entry(module).or_default().extend(imports);
            }
        }

        Self {
            expression,
            declarations,
            named_types,
            external_imports,
        }
    }
}
