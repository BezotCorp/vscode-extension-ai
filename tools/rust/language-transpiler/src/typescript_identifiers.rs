use std::collections::{BTreeMap, BTreeSet};

use syn::{ImplItem, Item, Type};

#[derive(Default)]
pub(crate) struct TypeScriptIdentifiers {
    bindings: BTreeMap<String, String>,
    used: BTreeSet<String>,
    next_index: usize,
}

impl TypeScriptIdentifiers {
    pub(crate) fn source_name(name: &str) -> &str {
        name.strip_prefix("r#").unwrap_or(name)
    }

    pub(crate) fn bindings(&self) -> BTreeMap<String, String> {
        self.bindings.clone()
    }

    pub(crate) fn restore_bindings(&mut self, bindings: BTreeMap<String, String>) {
        self.bindings = bindings;
    }

    pub(crate) fn binding(&self, name: &str) -> Option<&str> {
        self.bindings.get(name).map(String::as_str)
    }

    pub(crate) fn declare(&mut self, source: &str) -> String {
        let name = Self::source_name(source);

        let generated = if Self::valid_identifier(name)
            && !Self::reserved_identifier(name)
            && !name.starts_with("__rust_")
            && !self.used.contains(name)
        {
            name.to_owned()
        } else {
            let base = if Self::valid_identifier(name) && !name.starts_with("__rust_") {
                name
            } else {
                "__rust_binding"
            };

            loop {
                self.next_index += 1;

                let candidate = format!("{base}_{}", self.next_index);

                if !Self::reserved_identifier(&candidate) && !self.used.contains(&candidate) {
                    break candidate;
                }
            }
        };

        self.used.insert(generated.clone());

        self.bindings.insert(source.to_owned(), generated.clone());

        generated
    }

    pub(crate) fn method_name(value: &str) -> String {
        let mut output = String::new();
        let mut uppercase = false;

        for character in Self::source_name(value).chars() {
            if character == '_' {
                uppercase = true;

                continue;
            }

            if uppercase {
                output.extend(character.to_uppercase());

                uppercase = false;
            } else {
                output.push(character);
            }
        }

        output
    }

    pub(crate) fn field_name(items: &[Item], owner: &str, source: &str) -> String {
        let name = Self::source_name(source);

        let mut methods = BTreeSet::new();
        let mut fields = BTreeSet::new();

        methods.insert("constructor".to_owned());

        for item in items {
            match item {
                Item::Impl(implementation) if implementation.trait_.is_none() => {
                    let Type::Path(path) = implementation.self_ty.as_ref() else {
                        continue;
                    };

                    if !path
                        .path
                        .segments
                        .last()
                        .is_some_and(|segment| segment.ident == owner)
                    {
                        continue;
                    }

                    for item in &implementation.items {
                        if let ImplItem::Fn(method) = item {
                            methods.insert(Self::method_name(&method.sig.ident.to_string()));
                        }
                    }
                }

                Item::Struct(structure) if structure.ident == owner => {
                    for field in &structure.fields {
                        if let Some(identifier) = &field.ident {
                            fields.insert(Self::source_name(&identifier.to_string()).to_owned());
                        }
                    }

                    if structure.attrs.iter().any(|attribute| {
                        attribute.path().is_ident("derive")
                            && attribute.parse_args_with(
                                syn::punctuated::Punctuated::<
                                    syn::Path,
                                    syn::Token![,],
                                >::parse_terminated,
                            ).is_ok_and(|derivatives| {
                                derivatives.iter().any(
                                    |path| path.is_ident("Default"),
                                )
                            })
                    }) {
                        methods.insert("default".to_owned());
                    }
                }

                _ => {}
            }
        }

        if !methods.contains(name) {
            return name.to_owned();
        }

        let base = format!("__rust_field_{name}");
        let mut candidate = base.clone();
        let mut index = 0usize;

        while fields.contains(&candidate) || methods.contains(&candidate) {
            index += 1;

            candidate = format!("{base}_{index}");
        }

        candidate
    }

    fn valid_identifier(name: &str) -> bool {
        let mut characters = name.chars();

        let Some(first) = characters.next() else {
            return false;
        };

        (first == '_' || first == '$' || first.is_ascii_alphabetic())
            && characters.all(|character| {
                character == '_' || character == '$' || character.is_ascii_alphanumeric()
            })
    }

    fn reserved_identifier(name: &str) -> bool {
        matches!(
            name,
            "arguments"
                | "eval"
                | "await"
                | "yield"
                | "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "continue"
                | "debugger"
                | "default"
                | "delete"
                | "do"
                | "else"
                | "enum"
                | "export"
                | "extends"
                | "false"
                | "finally"
                | "for"
                | "function"
                | "if"
                | "implements"
                | "import"
                | "in"
                | "instanceof"
                | "interface"
                | "let"
                | "new"
                | "null"
                | "package"
                | "private"
                | "protected"
                | "public"
                | "return"
                | "static"
                | "super"
                | "switch"
                | "this"
                | "throw"
                | "true"
                | "try"
                | "typeof"
                | "var"
                | "void"
                | "while"
                | "with"
                | "undefined"
                | "process"
                | "console"
                | "BigInt"
                | "Number"
                | "String"
                | "Array"
                | "Map"
                | "Set"
                | "Error"
                | "TextEncoder"
        )
    }
}
