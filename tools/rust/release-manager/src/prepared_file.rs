use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};

use crate::{Result, invalid};

pub(crate) struct PreparedFile {
    path: PathBuf,
    before: Option<String>,
    after: String,
}

impl PreparedFile {
    pub(crate) fn new(
        root: &Path,
        relative: &Path,
        before: Option<String>,
        after: String,
    ) -> Result<Self> {
        if relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(invalid("Unsafe release file path").into());
        }

        let path = root.join(relative);
        let canonical_root = root.canonicalize()?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Release file has no parent"))?;

        if parent.canonicalize()? != canonical_root.join(relative.parent().unwrap_or(Path::new("")))
        {
            return Err(invalid(format!(
                "Release file parent is redirected: {}",
                path.display()
            ))
            .into());
        }

        let file = Self {
            path,
            before,
            after,
        };
        file.verify(file.before.as_deref())?;

        Ok(file)
    }

    fn verify(&self, expected: Option<&str>) -> Result<()> {
        let actual = match fs::symlink_metadata(&self.path) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
                Some(fs::read_to_string(&self.path)?)
            }
            Ok(_) => return Err(invalid("Release file is not a regular file").into()),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };

        if actual.as_deref() != expected {
            return Err(invalid(format!(
                "Release file differs from its analyzed state: {}",
                self.path.display()
            ))
            .into());
        }

        Ok(())
    }

    pub(crate) fn apply_all(files: &[Self]) -> Result<()> {
        let mut paths = BTreeSet::new();

        for file in files {
            if !paths.insert(&file.path) {
                return Err(invalid("Duplicate release file").into());
            }

            file.verify(file.before.as_deref())?;
        }

        for (index, file) in files.iter().enumerate() {
            let result = file
                .verify(file.before.as_deref())
                .and_then(|()| file.replace(Some(&file.after)));

            if let Err(error) = result {
                let mut failed = Vec::new();

                for previous in files[..index].iter().rev() {
                    if let Err(error) = previous
                        .verify(Some(&previous.after))
                        .and_then(|()| previous.replace(previous.before.as_deref()))
                    {
                        failed.push(format!("{}: {error}", previous.path.display()));
                    }
                }

                return Err(invalid(format!(
                    "Release preparation failed: {error}; rollback errors: {}",
                    failed.join("; ")
                ))
                .into());
            }
        }

        Ok(())
    }

    fn replace(&self, content: Option<&str>) -> Result<()> {
        let Some(content) = content else {
            fs::remove_file(&self.path)?;
            return Ok(());
        };

        let parent = self
            .path
            .parent()
            .ok_or_else(|| invalid("Release file has no parent"))?;

        for index in 0..1024 {
            let temporary = parent.join(format!(
                ".release-manager-{}-{index}.tmp",
                std::process::id()
            ));
            let mut file = match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
            {
                Ok(file) => file,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            };

            let result = (|| -> Result<()> {
                file.write_all(content.as_bytes())?;
                if let Ok(metadata) = fs::metadata(&self.path) {
                    file.set_permissions(metadata.permissions())?;
                }
                file.sync_all()?;
                Ok(())
            })();
            drop(file);

            let result = result.and_then(|()| {
                fs::rename(&temporary, &self.path)?;
                Ok(())
            });

            if result.is_err() {
                let _ = fs::remove_file(&temporary);
            }

            return result;
        }

        Err(invalid("Cannot allocate release preparation file").into())
    }
}
