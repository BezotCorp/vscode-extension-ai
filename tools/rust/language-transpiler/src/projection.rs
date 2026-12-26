use std::{
    fs,
    path::{Path, PathBuf},
};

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

    pub(crate) fn synchronized(&self, root: &Path) -> bool {
        fs::read_to_string(root.join(&self.relative_path))
            .map(|current| current == self.content)
            .unwrap_or(false)
    }

    pub(crate) fn write(&self, root: &Path) -> std::io::Result<()> {
        let path = root.join(&self.relative_path);

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::write(path, &self.content)
    }
}
