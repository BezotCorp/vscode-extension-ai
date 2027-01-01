use std::collections::BTreeSet;

use syn::{ImplItem, Item, Type};

use crate::ecosystem_rust::{DerivedDefault, RustIdentifier};

pub(crate) struct RustTypeMembers {
    fields: BTreeSet<String>,
    methods: Vec<String>,
    derives_default: bool,
}

impl RustTypeMembers {
    pub(crate) fn from_items(items: &[Item], owner: &str) -> Self {
        let mut fields = BTreeSet::new();
        let mut methods = Vec::new();
        let mut derives_default = false;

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
                            methods.push(method.sig.ident.to_string());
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
                        derives_default = true;
                    }
                }

                _ => {}
            }
        }

        Self {
            fields,
            methods,
            derives_default,
        }
    }

    pub(crate) fn fields(&self) -> &BTreeSet<String> {
        &self.fields
    }

    pub(crate) fn methods(&self) -> &[String] {
        &self.methods
    }

    pub(crate) fn derives_default(&self) -> bool {
        self.derives_default
    }
}
