use std::{
    error::Error,
    fs,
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
    path: PathBuf,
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

        self.source(root)?;

        Ok(())
    }

    pub(crate) fn materialize(
        &self,
        root: &Path,
        destination: &Path,
    ) -> Result<(), Box<dyn Error>> {
        let source = self.source(root)?;

        Self::copy_directory(&source, destination)
    }

    fn source(&self, root: &Path) -> Result<PathBuf, Box<dyn Error>> {
        if self.path.as_os_str().is_empty() {
            return Err("empty template path".into());
        }

        let mut source = root.canonicalize()?;

        for component in self.path.components() {
            let Component::Normal(name) = component else {
                return Err(format!("invalid template path: {}", self.path.display(),).into());
            };

            source.push(name);

            let metadata = fs::symlink_metadata(&source)?;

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
