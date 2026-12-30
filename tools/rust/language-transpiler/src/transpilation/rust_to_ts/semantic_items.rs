use std::collections::BTreeSet;

use syn::Item;

use crate::ecosystem_rust::{RustIdentifier, RustTypeMembers};

pub(crate) trait SemanticItems {
    fn typescript_field_name(&self, owner: &str, source: &str) -> String;
}

impl SemanticItems for [Item] {
    fn typescript_field_name(&self, owner: &str, source: &str) -> String {
        let name = str::source_name(source);

        let mut methods = BTreeSet::new();

        methods.insert("constructor".to_owned());

        let members = RustTypeMembers::from_items(self, owner);

        methods.extend(
            members
                .methods()
                .iter()
                .map(|name| str::source_name(name).to_owned()),
        );

        if members.derives_default() {
            methods.insert("default".to_owned());
        }

        let fields = members.fields();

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
