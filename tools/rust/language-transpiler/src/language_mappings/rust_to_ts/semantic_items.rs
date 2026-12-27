use std::collections::BTreeSet;

use syn::{ImplItem, Item, Type};

use crate::{ecosystem_rust::DerivedDefault, language_mappings::RustName};

pub(crate) trait SemanticItems {
    fn typescript_field_name(&self, owner: &str, source: &str) -> String;
}

impl SemanticItems for [Item] {
    fn typescript_field_name(&self, owner: &str, source: &str) -> String {
        let name = str::source_name(source);

        let mut methods = BTreeSet::new();
        let mut fields = BTreeSet::new();

        methods.insert("constructor".to_owned());

        for item in self {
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
                            methods.insert(str::method_name(&method.sig.ident.to_string()));
                        }
                    }
                }

                Item::Struct(structure) if structure.ident == owner => {
                    for field in &structure.fields {
                        if let Some(identifier) = &field.ident {
                            fields.insert(str::source_name(&identifier.to_string()).to_owned());
                        }
                    }

                    if structure.derives_default().unwrap_or(false) {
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
}
