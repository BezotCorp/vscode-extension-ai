use std::env;

pub(crate) struct Cli {
    arguments: Vec<String>,
}

impl Cli {
    pub(crate) fn new() -> Self {
        Self {
            arguments: env::args().skip(1).collect(),
        }
    }

    pub(crate) fn into_arguments(self) -> Vec<String> {
        self.arguments
    }
}
