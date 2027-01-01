use std::{
    collections::BTreeMap,
    error::Error,
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
};

use serde::Deserialize;
use uuid::{Uuid, Variant, Version};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Template {
    id: Uuid,
    name: String,
    description: String,
    arguments: Vec<String>,
    path: Option<PathBuf>,
    #[serde(default)]
    directories: Vec<PathBuf>,
    #[serde(default)]
    numbered_empty_files: BTreeMap<PathBuf, usize>,
    #[serde(default)]
    files: BTreeMap<PathBuf, String>,
}

impl Template {
    pub(crate) fn id(&self) -> Uuid {
        self.id
    }

    pub(crate) fn arguments(&self) -> &[String] {
        &self.arguments
    }

    pub(crate) fn validate(&self, root: &Path) -> Result<(), Box<dyn Error>> {
        if self.id.get_version() != Some(Version::SortRand)
            || self.id.get_variant() != Variant::RFC4122
        {
            return Err(format!("invalid UUIDv7: {}", self.id,).into());
        }

        if self.name.trim().is_empty() || self.description.trim().is_empty() {
            return Err(format!("missing template metadata: {}", self.id,).into());
        }

        if self.arguments.is_empty()
            || self
                .arguments
                .iter()
                .any(|argument| argument.is_empty() || argument.chars().any(char::is_whitespace))
        {
            return Err(format!("invalid template arguments: {}", self.id,).into());
        }

        if let Some(path) = &self.path {
            self.source(root, path)?;
        }

        for path in &self.directories {
            Self::validate_relative(path)?;
        }

        for path in self.files.keys() {
            Self::validate_relative(path)?;
        }

        for (path, count) in &self.numbered_empty_files {
            Self::validate_relative(path)?;

            if *count == 0 || *count > 10_000 {
                return Err("invalid numbered empty file count".into());
            }
        }

        Ok(())
    }

    pub(crate) fn materialize(
        &self,
        root: &Path,
        destination: &Path,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(path) = &self.path {
            Self::copy_directory(&self.source(root, path)?, destination)?;
        }

        for path in &self.directories {
            fs::create_dir_all(destination.join(path))?;
        }

        for (path, count) in &self.numbered_empty_files {
            let directory = destination.join(path);
            fs::create_dir_all(&directory)?;

            for index in 0..*count {
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(directory.join(format!("f{index}.txt")))?;
            }
        }

        for (path, content) in &self.files {
            let target = destination.join(path);

            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }

            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target)?
                .write_all(content.as_bytes())?;
        }

        Ok(())
    }

    fn validate_relative(path: &Path) -> Result<(), Box<dyn Error>> {
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(format!("invalid template path: {}", path.display()).into());
        }

        Ok(())
    }

    fn source(&self, root: &Path, path: &Path) -> Result<PathBuf, Box<dyn Error>> {
        Self::validate_relative(path)?;

        let mut source = root.canonicalize()?;

        for component in path.components() {
            let Component::Normal(name) = component else {
                return Err(format!("invalid template path: {}", path.display(),).into());
            };

            source.push(name);

            let metadata = fs::symlink_metadata(&source).map_err(|error| {
                format!("cannot inspect template path {}: {error}", source.display())
            })?;

            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(format!("invalid template directory: {}", source.display(),).into());
            }
        }

        Ok(source)
    }

    fn copy_directory(source: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let target = destination.join(entry.file_name());

            if file_type.is_dir() {
                fs::create_dir(&target)?;

                Self::copy_directory(&entry.path(), &target)?;
            } else if file_type.is_file() {
                fs::copy(entry.path(), target)?;
            } else {
                return Err(
                    format!("unsupported template entry: {}", entry.path().display(),).into(),
                );
            }
        }

        Ok(())
    }
}
