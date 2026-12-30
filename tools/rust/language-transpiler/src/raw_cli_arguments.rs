use std::env::{self, ArgsOs};

use crate::structured_cli_arguments::StructuredCliArguments;

pub(crate) struct RawCliArguments {
    arguments: ArgsOs,
}

impl RawCliArguments {
    pub(crate) fn collect() -> Self {
        Self {
            arguments: env::args_os(),
        }
    }

    pub(crate) fn structure(self) -> StructuredCliArguments {
        StructuredCliArguments::new(self.arguments.skip(1).collect())
    }
}
