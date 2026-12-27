use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

pub(crate) struct RustSourceDirectory {
    root: PathBuf,
}

impl RustSourceDirectory {
    pub(crate) fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub(crate) fn rust_files(&self) -> Result<Vec<PathBuf>, Box<dyn Error>> {
        let mut files = Vec::new();

        self.collect(&self.root, &mut files)?;

        files.sort();

        Ok(files)
    }

    fn collect(&self, directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();

            if entry.file_type()?.is_dir() {
                self.collect(&path, files)?;

                continue;
            }

            if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
                files.push(path);
            }
        }

        Ok(())
    }
}
