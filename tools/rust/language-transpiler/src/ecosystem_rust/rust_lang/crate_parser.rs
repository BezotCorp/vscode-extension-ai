use syn::{Item, Visibility};

use crate::ecosystem_rust::RustDeclaration;

pub(crate) struct CrateParser {
    include_internal: bool,
}

impl CrateParser {
    pub(crate) fn new(include_internal: bool) -> Self {
        Self { include_internal }
    }

    pub(crate) fn parse(&self, items: &[Item]) -> Vec<RustDeclaration> {
        items
            .iter()
            .filter_map(|item| match item {
                Item::Struct(item) if self.includes(&item.vis) => {
                    Some(RustDeclaration::Struct { item: item.clone() })
                }

                Item::Enum(item) if self.includes(&item.vis) => {
                    Some(RustDeclaration::Enum { item: item.clone() })
                }

                Item::Type(item) if self.includes(&item.vis) => {
                    Some(RustDeclaration::Alias { item: item.clone() })
                }

                _ => None,
            })
            .collect()
    }

    fn includes(&self, visibility: &Visibility) -> bool {
        self.include_internal || matches!(visibility, Visibility::Public(_))
    }
}
