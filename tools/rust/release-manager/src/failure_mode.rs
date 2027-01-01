use crate::{Result, invalid};

#[derive(Clone, Copy, Debug)]
pub(crate) enum FailureMode {
    Warning,
    Error,
}

impl FailureMode {
    pub(crate) fn parse(value: &str) -> Result<Self> {
        match value {
            "warning" => Ok(Self::Warning),
            "error" => Ok(Self::Error),
            _ => Err(invalid(format!("Unknown mode: {value}. Expected warning or error",)).into()),
        }
    }

    pub(crate) fn handle(self, result: Result<()>) -> Result<()> {
        match (self, result) {
            (_, Ok(())) => Ok(()),

            (Self::Warning, Err(error)) => {
                eprintln!("release-manager warning: {error}");
                Ok(())
            }

            (Self::Error, Err(error)) => Err(error),
        }
    }
}
