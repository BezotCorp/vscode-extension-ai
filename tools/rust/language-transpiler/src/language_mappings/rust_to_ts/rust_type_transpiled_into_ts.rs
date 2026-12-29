use crate::ecosystem_ecmascript::TypeScriptType;

use std::error::Error;

use crate::language_mappings::{
    CharTs, DurationTs, F32Ts, I8Ts, I16Ts, I32Ts, I64Ts, I128Ts, IsizeTs, SocketAddrTs, U8Ts,
    U16Ts, U32Ts, U64Ts, U128Ts, UsizeTs,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum RustTypeTranspiledIntoTs {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    I128,
    U128,
    Isize,
    Usize,
    F32,
    Char,
    Duration,
    SocketAddr,
}

impl RustTypeTranspiledIntoTs {
    pub(crate) fn from_rust_ident(rust_ident: &str) -> Option<Self> {
        match rust_ident {
            "i8" => Some(Self::I8),
            "u8" => Some(Self::U8),
            "i16" => Some(Self::I16),
            "u16" => Some(Self::U16),
            "i32" => Some(Self::I32),
            "u32" => Some(Self::U32),
            "i64" => Some(Self::I64),
            "u64" => Some(Self::U64),
            "i128" => Some(Self::I128),
            "u128" => Some(Self::U128),
            "isize" => Some(Self::Isize),
            "usize" => Some(Self::Usize),
            "f32" => Some(Self::F32),
            "char" => Some(Self::Char),
            _ => None,
        }
    }

    pub(crate) fn from_rust_path(path: &str) -> Option<Self> {
        match path {
            "std::time::Duration" | "core::time::Duration" => Some(Self::Duration),

            "std::net::SocketAddr" => Some(Self::SocketAddr),

            _ => None,
        }
    }

    pub(crate) fn typescript_name(self) -> &'static str {
        match self {
            Self::I8 => I8Ts::NAME,
            Self::U8 => U8Ts::NAME,
            Self::I16 => I16Ts::NAME,
            Self::U16 => U16Ts::NAME,
            Self::I32 => I32Ts::NAME,
            Self::U32 => U32Ts::NAME,
            Self::I64 => I64Ts::NAME,
            Self::U64 => U64Ts::NAME,
            Self::I128 => I128Ts::NAME,
            Self::U128 => U128Ts::NAME,
            Self::Isize => IsizeTs::NAME,
            Self::Usize => UsizeTs::NAME,
            Self::F32 => F32Ts::NAME,
            Self::Char => CharTs::NAME,
            Self::Duration => DurationTs::NAME,
            Self::SocketAddr => SocketAddrTs::NAME,
        }
    }

    pub(crate) fn typescript_constructor_name(self) -> &'static str {
        match self {
            Self::I8 => "i8",
            Self::U8 => "u8",
            Self::I16 => "i16",
            Self::U16 => "u16",
            Self::I32 => "i32",
            Self::U32 => "u32",
            Self::I64 => "i64",
            Self::U64 => "u64",
            Self::I128 => "i128",
            Self::U128 => "u128",
            Self::Isize => "isize",
            Self::Usize => "usize",
            Self::F32 => "f32",
            Self::Char => "rustChar",
            Self::Duration => "rustDuration",
            Self::SocketAddr => "rustSocketAddr",
        }
    }

    pub(crate) fn is_integer(self) -> bool {
        matches!(
            self,
            Self::I8
                | Self::U8
                | Self::I16
                | Self::U16
                | Self::I32
                | Self::U32
                | Self::I64
                | Self::U64
                | Self::I128
                | Self::U128
                | Self::Isize
                | Self::Usize
        )
    }

    /* The TypeScript type that refers to this declaration. */
    pub(crate) fn typescript_type(self) -> TypeScriptType<RustTypeTranspiledIntoTs> {
        TypeScriptType::<RustTypeTranspiledIntoTs>::declared(self.typescript_name(), self)
    }

    pub(crate) fn definition(self, pointer_width: u16) -> Result<String, Box<dyn Error>> {
        match self {
            Self::I8 => Ok(I8Ts::TYPE.to_owned()),
            Self::U8 => Ok(U8Ts::TYPE.to_owned()),
            Self::I16 => Ok(I16Ts::TYPE.to_owned()),
            Self::U16 => Ok(U16Ts::TYPE.to_owned()),
            Self::I32 => Ok(I32Ts::TYPE.to_owned()),
            Self::U32 => Ok(U32Ts::TYPE.to_owned()),
            Self::I64 => Ok(I64Ts::TYPE.to_owned()),
            Self::U64 => Ok(U64Ts::TYPE.to_owned()),
            Self::I128 => Ok(I128Ts::TYPE.to_owned()),
            Self::U128 => Ok(U128Ts::TYPE.to_owned()),
            Self::Isize => IsizeTs::definition(pointer_width),
            Self::Usize => UsizeTs::definition(pointer_width),
            Self::F32 => Ok(F32Ts::TYPE.to_owned()),
            Self::Char => Ok(CharTs::TYPE.to_owned()),
            Self::Duration => Ok(DurationTs::TYPE.to_owned()),
            Self::SocketAddr => Ok(SocketAddrTs::TYPE.to_owned()),
        }
    }
}
