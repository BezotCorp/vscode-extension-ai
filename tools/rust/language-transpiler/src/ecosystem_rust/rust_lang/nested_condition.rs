use syn::{Attribute, Item, visit::Visit};

pub(crate) struct NestedCondition {
    found: bool,
}

impl<'ast> Visit<'ast> for NestedCondition {
    fn visit_attribute(&mut self, attribute: &'ast Attribute) {
        if attribute.path().is_ident("cfg") || attribute.path().is_ident("cfg_attr") {
            self.found = true;
        }
    }
}

impl NestedCondition {
    pub(crate) fn contains(item: &Item) -> bool {
        let mut visitor = Self { found: false };

        visitor.visit_item(item);

        visitor.found
    }
}
