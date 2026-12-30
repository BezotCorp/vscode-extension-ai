use std::{
    error::Error,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

pub(crate) trait GeneratedPath {
    fn normalized(&self) -> Result<PathBuf, Box<dyn Error>>;

    fn validate_directory_ancestors(&self) -> Result<(), Box<dyn Error>>;

    fn relative_path_to(&self, destination: &Path) -> Result<String, Box<dyn Error>>;

    fn manifest_entry(&self) -> String;

    fn validate_generated_entry(&self, directory: bool) -> Result<(), Box<dyn Error>>;
}

impl GeneratedPath for Path {
    fn normalized(&self) -> Result<PathBuf, Box<dyn Error>> {
        let absolute = std::path::absolute(self)?;

        let mut normalized = PathBuf::new();

        for component in absolute.components() {
            match component {
                Component::CurDir => {}

                Component::ParentDir => {
                    if !normalized.pop() {
                        return Err("invalid parent path component".into());
                    }
                }

                component => normalized.push(component.as_os_str()),
            }
        }

        Ok(normalized)
    }

    fn validate_directory_ancestors(&self) -> Result<(), Box<dyn Error>> {
        let absolute = std::path::absolute(self)?;
        let mut current = PathBuf::new();

        for component in absolute.components() {
            match component {
                Component::CurDir => {}

                Component::ParentDir => {
                    if !current.pop() {
                        return Err("invalid generated directory ancestor".into());
                    }
                }

                Component::Prefix(prefix) => current.push(prefix.as_os_str()),

                component => {
                    current.push(component.as_os_str());
                    current.validate_generated_entry(true)?;
                }
            }
        }

        Ok(())
    }

    fn relative_path_to(&self, destination: &Path) -> Result<String, Box<dyn Error>> {
        let origin = self.normalized()?;
        let destination = destination.normalized()?;

        let origin = origin.components().collect::<Vec<_>>();
        let destination = destination.components().collect::<Vec<_>>();

        let common = origin
            .iter()
            .zip(&destination)
            .take_while(|(left, right)| left == right)
            .count();

        if common == 0 {
            return Err("generated project paths have no common filesystem root".into());
        }

        let mut result = PathBuf::new();

        for _ in common..origin.len() {
            result.push("..");
        }

        for component in &destination[common..] {
            result.push(component.as_os_str());
        }

        let value = result.to_string_lossy().replace('\\', "/");

        if value.is_empty() {
            return Err("dependent projects have identical output paths".into());
        }

        if value.starts_with("..") {
            Ok(value)
        } else {
            Ok(format!("./{value}"))
        }
    }

    fn manifest_entry(&self) -> String {
        self.display().to_string().replace('\\', "/")
    }

    fn validate_generated_entry(&self, directory: bool) -> Result<(), Box<dyn Error>> {
        match fs::symlink_metadata(self) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink()
                    || (directory && !metadata.is_dir())
                    || (!directory && !metadata.is_file())
                {
                    return Err(
                        format!("unsafe generated filesystem entry: {}", self.display(),).into(),
                    );
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        Ok(())
    }
}
