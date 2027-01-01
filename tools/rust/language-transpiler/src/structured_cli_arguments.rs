use std::ffi::OsString;

pub(crate) struct StructuredCliArguments {
    arguments: Vec<OsString>,
}

impl StructuredCliArguments {
    pub(crate) fn new(arguments: Vec<OsString>) -> Self {
        Self { arguments }
    }

    pub(crate) fn into_arguments(self) -> Vec<OsString> {
        self.arguments
    }
}
