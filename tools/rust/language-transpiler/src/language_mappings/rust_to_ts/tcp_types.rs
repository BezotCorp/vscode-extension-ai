use std::error::Error;

use crate::{ecosystem_ecmascript::JsEnvironment, language_mappings::MappedType};

/* The TypeScript types that express a TCP listener and stream. */
#[derive(Clone, Copy)]
pub(crate) enum TcpTypes {
    Node,
    Bun,
    Deno,
    NoBrowserEquivalent,
    UnknownEnvironment,
}

impl TcpTypes {
    pub(crate) fn for_environment(environment: Option<JsEnvironment>) -> Self {
        match environment {
            Some(JsEnvironment::Node) => Self::Node,
            Some(JsEnvironment::Bun) => Self::Bun,
            Some(JsEnvironment::Deno) => Self::Deno,
            Some(JsEnvironment::Browser) => Self::NoBrowserEquivalent,
            None => Self::UnknownEnvironment,
        }
    }

    pub(crate) fn listener(self) -> Result<MappedType, Box<dyn Error>> {
        match self {
            Self::Node => Ok(MappedType::external(
                "./node_runtime",
                "NodeTcpListener",
                "NodeTcpListener",
            )),

            Self::Bun => Ok(MappedType::external(
                "node:net",
                "Server as BunTcpListener",
                "BunTcpListener",
            )),

            Self::Deno => Ok(MappedType::raw("Deno.TcpListener")),

            Self::NoBrowserEquivalent => Err("TcpListener has no native browser equivalent".into()),

            Self::UnknownEnvironment => {
                Err("cannot map TcpListener without a detected TypeScript runtime".into())
            }
        }
    }

    pub(crate) fn stream(self) -> Result<MappedType, Box<dyn Error>> {
        match self {
            Self::Node => Ok(MappedType::external(
                "node:net",
                "Socket as NodeTcpStream",
                "NodeTcpStream",
            )),

            Self::Bun => Ok(MappedType::external(
                "node:net",
                "Socket as BunTcpStream",
                "BunTcpStream",
            )),

            Self::Deno => Ok(MappedType::raw("Deno.TcpConn")),

            Self::NoBrowserEquivalent => Err("TcpStream has no native browser equivalent".into()),

            Self::UnknownEnvironment => {
                Err("cannot map TcpStream without a detected TypeScript runtime".into())
            }
        }
    }
}
