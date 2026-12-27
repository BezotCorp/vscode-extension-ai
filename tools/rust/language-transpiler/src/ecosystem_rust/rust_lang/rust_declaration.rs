use syn::{Generics, ItemEnum, ItemStruct, ItemType};

use crate::ecosystem_rust::RustSourceContext;

pub(crate) enum RustDeclaration {
    Struct {
        item: ItemStruct,
        context: RustSourceContext,
    },
    Enum {
        item: ItemEnum,
        context: RustSourceContext,
    },
    Alias {
        item: ItemType,
        context: RustSourceContext,
    },
}

impl RustDeclaration {
    pub(crate) fn name(&self) -> String {
        match self {
            Self::Struct { item, .. } => item.ident.to_string(),
            Self::Enum { item, .. } => item.ident.to_string(),
            Self::Alias { item, .. } => item.ident.to_string(),
        }
    }

    pub(crate) fn generics(&self) -> &Generics {
        match self {
            Self::Struct { item, .. } => &item.generics,
            Self::Enum { item, .. } => &item.generics,
            Self::Alias { item, .. } => &item.generics,
        }
    }
}
