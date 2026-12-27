use syn::{Generics, ItemEnum, ItemStruct, ItemType};

use crate::{ecosystem_ecmascript::TypeScriptText, ecosystem_rust::RustSourceContext};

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

    /* A type is written to the file named after it, as its behavior is. */
    pub(crate) fn output_stem(&self) -> String {
        self.name().snake_case()
    }

    pub(crate) fn generics(&self) -> &Generics {
        match self {
            Self::Struct { item, .. } => &item.generics,
            Self::Enum { item, .. } => &item.generics,
            Self::Alias { item, .. } => &item.generics,
        }
    }
}
