use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use crate::{
    projection::Projection, typescript_runtime::TypeScriptRuntime,
    typescript_validator::TypeScriptValidator,
};

pub(crate) struct GeneratedDirectory {
    root: PathBuf,
    projections: Vec<Projection>,
    dependencies: Vec<GeneratedDirectory>,
}

impl GeneratedDirectory {
    const MANIFEST: &'static str = ".language-transpiler-files";

    pub(crate) fn new(
        root: impl Into<PathBuf>,
        projections: Vec<Projection>,
        dependencies: Vec<GeneratedDirectory>,
    ) -> Self {
        Self {
            root: root.into(),
            projections,
            dependencies,
        }
    }

    pub(crate) fn generate(&self, runtime: TypeScriptRuntime) -> Result<(), Box<dyn Error>> {
        let previous = self.previous_files()?;
        let expected = self.expected_files();

        self.validate_paths(&previous, &expected)?;

        fs::create_dir_all(&self.root)?;

        self.validate_projections(runtime)?;

        self.validate_paths(&previous, &expected)?;

        let mut written = 0usize;
        let mut unchanged = 0usize;
        let mut removed = 0usize;

        for projection in &self.projections {
            if projection.synchronized(&self.root) {
                unchanged += 1;
            } else {
                projection.write(&self.root)?;
                written += 1;
            }
        }

        for stale in previous.difference(&expected) {
            let path = self.root.join(stale);

            if path.is_file() {
                fs::remove_file(path)?;
                removed += 1;
            }
        }

        let manifest = self.manifest_content();

        let manifest_path = self.root.join(Self::MANIFEST);

        if fs::read_to_string(&manifest_path).ok().as_deref() != Some(&manifest) {
            fs::write(manifest_path, manifest)?;
        }

        println!(
            "language-transpiler: {} written, {} unchanged, {} removed.",
            written, unchanged, removed,
        );

        Ok(())
    }

    pub(crate) fn check(&self) -> Result<(), Box<dyn Error>> {
        let previous = self.previous_files()?;
        let expected = self.expected_files();

        self.validate_paths(&previous, &expected)?;

        let mut differences = BTreeSet::new();

        for projection in &self.projections {
            if !projection.synchronized(&self.root) {
                differences.insert(Self::manifest_entry(projection.relative_path()));
            }
        }

        for stale in previous.difference(&expected) {
            if self.root.join(stale).is_file() {
                differences.insert(stale.clone());
            }
        }

        let manifest_path = self.root.join(Self::MANIFEST);

        if fs::read_to_string(&manifest_path).ok().as_deref() != Some(&self.manifest_content()) {
            differences.insert(Self::MANIFEST.to_owned());
        }

        if differences.is_empty() {
            println!("language-transpiler: generated TypeScript is synchronized.");
            return Ok(());
        }

        Err(format!(
            "generated TypeScript is not synchronized:\n{}",
            differences
                .into_iter()
                .map(|path| format!("  {path}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
        .into())
    }

    fn validate_projections(&self, runtime: TypeScriptRuntime) -> Result<(), Box<dyn Error>> {
        let directory = self.create_validation_directory()?;

        let validation = (|| -> Result<(), Box<dyn Error>> {
            if self.dependencies.is_empty() {
                for projection in &self.projections {
                    projection.write(&directory)?;
                }

                TypeScriptValidator::validate(&directory, runtime)
            } else {
                let mut common = Self::normalized_path(&self.root)?;

                self.common_root(&mut common)?;

                let projects = directory.join("projects");

                let staged = self.stage(&projects, &common)?;

                TypeScriptValidator::validate_project(&staged)
            }
        })();

        let cleanup = fs::remove_dir_all(&directory);

        match (validation, cleanup) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(error), Ok(())) => Err(error),
            (Ok(()), Err(error)) => Err(format!(
                "cannot remove validation directory {}: {error}",
                directory.display(),
            )
            .into()),
            (Err(validation_error), Err(cleanup_error)) => Err(format!(
                "{validation_error}; cannot remove validation directory {}: {cleanup_error}",
                directory.display(),
            )
            .into()),
        }
    }

    pub(crate) fn normalized_path(path: &Path) -> Result<PathBuf, Box<dyn Error>> {
        let absolute = std::path::absolute(path)?;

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

    pub(crate) fn relative_path(
        origin: &Path,
        destination: &Path,
    ) -> Result<String, Box<dyn Error>> {
        let origin = Self::normalized_path(origin)?;
        let destination = Self::normalized_path(destination)?;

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

    fn common_root(&self, common: &mut PathBuf) -> Result<(), Box<dyn Error>> {
        let root = Self::normalized_path(&self.root)?;

        while !root.starts_with(common.as_path()) {
            if !common.pop() {
                return Err("generated projects have no common root".into());
            }
        }

        for dependency in &self.dependencies {
            dependency.common_root(common)?;
        }

        Ok(())
    }

    fn stage(&self, directory: &Path, common: &Path) -> Result<PathBuf, Box<dyn Error>> {
        let root = Self::normalized_path(&self.root)?;
        let target = directory.join(root.strip_prefix(common)?);

        fs::create_dir_all(&target)?;

        for dependency in &self.dependencies {
            dependency.stage(directory, common)?;
        }

        for projection in &self.projections {
            projection.write(&target)?;
        }

        Ok(target)
    }

    fn create_validation_directory(&self) -> Result<PathBuf, Box<dyn Error>> {
        let process_id = std::process::id();

        for index in 0..1024 {
            let directory = self.root.join(format!(
                ".language-transpiler-validation-{process_id}-{index}"
            ));

            match fs::create_dir(&directory) {
                Ok(()) => return Ok(directory),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }

        Err("cannot allocate a TypeScript validation directory".into())
    }

    fn manifest_entry(path: &Path) -> String {
        path.display().to_string().replace('\\', "/")
    }

    fn expected_files(&self) -> BTreeSet<String> {
        self.projections
            .iter()
            .map(|projection| Self::manifest_entry(projection.relative_path()))
            .collect()
    }

    fn previous_files(&self) -> Result<BTreeSet<String>, Box<dyn Error>> {
        let path = self.root.join(Self::MANIFEST);

        self.validate_path(Path::new(Self::MANIFEST))?;

        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(BTreeSet::new());
            }
            Err(error) => return Err(error.into()),
        };

        let mut files = BTreeSet::new();

        for line in content.lines() {
            if line.is_empty() {
                continue;
            }

            let normalized = line.replace('\\', "/");

            self.validate_generated_path(Path::new(&normalized))?;

            if !files.insert(normalized) {
                return Err(format!("duplicate generated path: {line}").into());
            }
        }

        Ok(files)
    }

    fn validate_paths(
        &self,
        previous: &BTreeSet<String>,
        expected: &BTreeSet<String>,
    ) -> Result<(), Box<dyn Error>> {
        self.validate_path(Path::new(Self::MANIFEST))?;

        if expected.len() != self.projections.len() {
            return Err("duplicate generated projection paths".into());
        }

        for path in previous.union(expected) {
            self.validate_generated_path(Path::new(path))?;
        }

        Ok(())
    }

    fn validate_generated_path(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let entry = Self::manifest_entry(path);

        if entry.split('/').any(|component| {
            component.is_empty()
                || component == "."
                || component == ".."
                || component.contains(':')
                || component.chars().any(char::is_control)
        }) {
            return Err(format!("invalid generated path: {entry}").into());
        }

        let allowed = path == Path::new("package.json")
            || path == Path::new("tsconfig.json")
            || (path.starts_with("src")
                && path.extension().is_some_and(|extension| extension == "ts"));

        if !allowed {
            return Err(format!("invalid generated path: {}", path.display()).into());
        }

        self.validate_path(path)
    }

    fn validate_path(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(format!("unsafe generated path: {}", path.display()).into());
        }

        let mut current = self.root.clone();

        Self::validate_existing_path(&current, true)?;

        let mut components = path.components().peekable();

        while let Some(component) = components.next() {
            current.push(component.as_os_str());

            Self::validate_existing_path(&current, components.peek().is_some())?;
        }

        Ok(())
    }

    fn validate_existing_path(path: &Path, directory: bool) -> Result<(), Box<dyn Error>> {
        match fs::symlink_metadata(path) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink()
                    || (directory && !metadata.is_dir())
                    || (!directory && !metadata.is_file())
                {
                    return Err(
                        format!("unsafe generated filesystem entry: {}", path.display(),).into(),
                    );
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        Ok(())
    }

    fn manifest_content(&self) -> String {
        let files = self.expected_files();

        if files.is_empty() {
            String::new()
        } else {
            format!("{}\n", files.into_iter().collect::<Vec<_>>().join("\n"))
        }
    }
}
