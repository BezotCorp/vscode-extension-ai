use std::error::Error;

use quote::ToTokens;
use syn::{ExprLit, Lit};

pub(crate) trait LiteralExpression {
    fn typescript_literal(&self) -> Result<String, Box<dyn Error>>;
}

impl LiteralExpression for ExprLit {
    fn typescript_literal(&self) -> Result<String, Box<dyn Error>> {
        match &self.lit {
            Lit::Str(value) => Ok(format!("{:?}", value.value(),)),

            Lit::Char(value) => Ok(format!("{:?}", value.value().to_string(),)),

            Lit::Byte(value) => Ok(value.value().to_string()),

            Lit::Int(value) => Ok(value.base10_digits().to_owned()),

            Lit::Float(value) => Ok(value.base10_digits().to_owned()),

            Lit::Bool(value) => Ok(value.value.to_string()),

            other => Err(format!(
                "unsupported reachable Rust literal: {}",
                other.to_token_stream(),
            )
            .into()),
        }
    }
}
