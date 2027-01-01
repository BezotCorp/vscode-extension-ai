use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub(crate) struct Projection {
    relative_path: PathBuf,
    content: String,
}

impl Projection {
    pub(crate) fn new(relative_path: impl Into<PathBuf>, content: impl Into<String>) -> Self {
        Self {
            relative_path: relative_path.into(),
            content: content.into(),
        }
    }

    pub(crate) fn relative_path(&self) -> &Path {
        &self.relative_path
    }

    pub(crate) fn relocated(&self, relative_path: impl Into<PathBuf>) -> Self {
        Self::new(relative_path, self.content.clone())
    }

    pub(crate) fn synchronized(&self, root: &Path) -> bool {
        fs::read_to_string(root.join(&self.relative_path))
            .map(|current| current == self.content)
            .unwrap_or(false)
    }

    pub(crate) fn synchronization_diagnostic(&self, root: &Path) -> Option<String> {
        let path = root.join(&self.relative_path);

        let current = match fs::read(&path) {
            Ok(content) => content,
            Err(error) => {
                return Some(format!("cannot read {}: {error}", path.display()));
            }
        };

        let expected = self.content.as_bytes();

        if current == expected {
            return None;
        }

        let offset = current
            .iter()
            .zip(expected.iter())
            .position(|(actual, expected)| actual != expected)
            .unwrap_or(current.len().min(expected.len()));

        Some(format!(
            "{}: first difference at byte {offset}; expected {:?}, actual {:?}; expected size {}, actual size {}",
            path.display(),
            expected.get(offset),
            current.get(offset),
            expected.len(),
            current.len(),
        ))
    }

    pub(crate) fn write(&self, root: &Path) -> std::io::Result<()> {
        let path = root.join(&self.relative_path);

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        Self::replace_file(&path, &self.content)
    }

    pub(crate) fn replace_file(path: &Path, content: &str) -> io::Result<()> {
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(ErrorKind::InvalidInput, "file has no parent directory")
        })?;

        let process_id = std::process::id();

        for index in 0..1024 {
            let temporary = parent.join(format!(".language-transpiler-write-{process_id}-{index}"));

            let mut file = match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
            {
                Ok(file) => file,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            };

            let result = file.write_all(content.as_bytes());

            drop(file);

            let result = result.and_then(|()| fs::rename(&temporary, path));

            if result.is_err() {
                let _ = fs::remove_file(&temporary);
            }

            return result;
        }

        Err(io::Error::new(
            ErrorKind::AlreadyExists,
            "cannot allocate temporary projection file",
        ))
    }
}
