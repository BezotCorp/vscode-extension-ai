use std::error::Error;

use crate::ecosystem_ecmascript::{JsEnvironment, TypeScriptType};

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

    pub(crate) fn listener<D: Ord>(self) -> Result<TypeScriptType<D>, Box<dyn Error>> {
        match self {
            Self::Node => Ok(TypeScriptType::external(
                "node:net",
                "Server as NodeTcpListener",
                "NodeTcpListener",
            )),

            Self::Bun => Ok(TypeScriptType::external(
                "node:net",
                "Server as BunTcpListener",
                "BunTcpListener",
            )),

            Self::Deno => Ok(TypeScriptType::raw("Deno.TcpListener")),

            Self::NoBrowserEquivalent => Err("TcpListener has no native browser equivalent".into()),

            Self::UnknownEnvironment => {
                Err("cannot map TcpListener without a detected TypeScript runtime".into())
            }
        }
    }

    pub(crate) fn stream<D: Ord>(self) -> Result<TypeScriptType<D>, Box<dyn Error>> {
        match self {
            Self::Node => Ok(TypeScriptType::external(
                "node:net",
                "Socket as NodeTcpStream",
                "NodeTcpStream",
            )),

            Self::Bun => Ok(TypeScriptType::external(
                "node:net",
                "Socket as BunTcpStream",
                "BunTcpStream",
            )),

            Self::Deno => Ok(TypeScriptType::raw("Deno.TcpConn")),

            Self::NoBrowserEquivalent => Err("TcpStream has no native browser equivalent".into()),

            Self::UnknownEnvironment => {
                Err("cannot map TcpStream without a detected TypeScript runtime".into())
            }
        }
    }
}
