use std::collections::BTreeSet;

use syn::{Pat, visit::Visit};

#[derive(Default)]
pub(crate) struct BoundNames {
    names: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for BoundNames {
    fn visit_pat(&mut self, pattern: &'ast Pat) {
        if let Pat::Ident(identifier) = pattern {
            self.names.insert(identifier.ident.to_string());
        }

        syn::visit::visit_pat(self, pattern);
    }
}

impl BoundNames {
    pub(crate) fn collect(pattern: &Pat) -> BTreeSet<String> {
        let mut visitor = Self::default();

        visitor.visit_pat(pattern);

        visitor.names
    }
}
