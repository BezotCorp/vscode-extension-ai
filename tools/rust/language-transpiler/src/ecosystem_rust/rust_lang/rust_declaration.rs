use syn::{Generics, ItemEnum, ItemStruct, ItemType};

use crate::ecosystem_rust::RustIdentifier;

pub(crate) enum RustDeclaration {
    Struct { item: ItemStruct },
    Enum { item: ItemEnum },
    Alias { item: ItemType },
}

impl RustDeclaration {
    pub(crate) fn name(&self) -> String {
        let name = match self {
            Self::Struct { item } => item.ident.to_string(),
            Self::Enum { item } => item.ident.to_string(),
            Self::Alias { item } => item.ident.to_string(),
        };

        name.as_str().source_name().to_owned()
    }

    pub(crate) fn generics(&self) -> &Generics {
        match self {
            Self::Struct { item } => &item.generics,
            Self::Enum { item } => &item.generics,
            Self::Alias { item } => &item.generics,
        }
    }
}
