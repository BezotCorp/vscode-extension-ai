use std::collections::BTreeSet;

use syn::{Block, Signature, visit::Visit};

use crate::ecosystem_rust::RustIdentifier;

/* Every name the function's source binds or reads on its own. */
#[derive(Default)]
pub(crate) struct SourceNames {
    names: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for SourceNames {
    fn visit_pat_ident(&mut self, pattern: &'ast syn::PatIdent) {
        let name = pattern.ident.to_string();

        self.names.insert(str::source_name(&name).to_owned());
        syn::visit::visit_pat_ident(self, pattern);
    }
}

impl SourceNames {
    pub(crate) fn collect(signature: &Signature, block: &Block) -> BTreeSet<String> {
        let mut visitor = Self::default();

        visitor.visit_signature(signature);
        visitor.visit_block(block);

        visitor.names
    }
}
