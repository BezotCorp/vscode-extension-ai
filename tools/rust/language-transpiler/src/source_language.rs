use std::{error::Error, path::Path};

#[derive(Clone, Copy, Debug)]
pub(crate) enum SourceLanguage {
    Rust,
}

impl SourceLanguage {
    pub(crate) fn detect(source: &Path) -> Result<Self, Box<dyn Error>> {
        if source.join("Cargo.toml").is_file() {
            return Ok(Self::Rust);
        }

        Err(format!("unsupported source project: {}", source.display(),).into())
    }
}
