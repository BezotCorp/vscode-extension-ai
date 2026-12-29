use std::{error::Error, fs, path::Path};

use syn::File;

use crate::ecosystem_rust::RustSourceDirectory;

pub(crate) struct RustSyntax {
    files: Vec<File>,
}

impl RustSyntax {
    pub(crate) fn parse(crate_root: &Path) -> Result<Self, Box<dyn Error>> {
        let source_root = crate_root.join("src");

        if !source_root.is_dir() {
            return Err(format!(
                "crate source directory not found: {}",
                source_root.display(),
            )
            .into());
        }

        let paths = RustSourceDirectory::new(source_root).rust_files()?;

        let mut files = Vec::with_capacity(paths.len());

        for path in paths {
            let source = fs::read_to_string(&path)?;

            let syntax = syn::parse_file(&source)
                .map_err(|error| format!("cannot parse {}: {error}", path.display(),))?;

            files.push(syntax);
        }

        Ok(Self { files })
    }

    pub(crate) fn files(&self) -> &[File] {
        &self.files
    }

    pub(crate) fn into_files(self) -> Vec<File> {
        self.files
    }
}
