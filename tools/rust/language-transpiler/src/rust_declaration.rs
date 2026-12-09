use std::{
    error::Error,
    path::{Path, PathBuf},
};

use syn::{Generics, ItemEnum, ItemStruct, ItemType};

use crate::rust_source_context::RustSourceContext;

pub(crate) enum RustDeclaration {
    Struct {
        item: ItemStruct,
        source: PathBuf,
        context: RustSourceContext,
    },
    Enum {
        item: ItemEnum,
        source: PathBuf,
        context: RustSourceContext,
    },
    Alias {
        item: ItemType,
        source: PathBuf,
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

    pub(crate) fn source(&self) -> &Path {
        match self {
            Self::Struct { source, .. }
            | Self::Enum { source, .. }
            | Self::Alias { source, .. } => source,
        }
    }

    pub(crate) fn context(&self) -> &RustSourceContext {
        match self {
            Self::Struct { context, .. }
            | Self::Enum { context, .. }
            | Self::Alias { context, .. } => context,
        }
    }

    pub(crate) fn output_stem(&self) -> Result<String, Box<dyn Error>> {
        self.source()
            .file_stem()
            .and_then(|value| value.to_str())
            .map(ToOwned::to_owned)
            .ok_or_else(|| {
                format!("invalid Rust source filename: {}", self.source().display()).into()
            })
    }

    pub(crate) fn generics(&self) -> &Generics {
        match self {
            Self::Struct { item, .. } => &item.generics,
            Self::Enum { item, .. } => &item.generics,
            Self::Alias { item, .. } => &item.generics,
        }
    }
}
