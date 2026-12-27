use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use crate::{
    ecosystem_ecmascript::{JsEnvironment, TypeChecker, TypeScriptValidator},
    generated_path::GeneratedPath,
    projection::Projection,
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

    pub(crate) fn generate(
        &self,
        environment: Option<JsEnvironment>,
    ) -> Result<(), Box<dyn Error>> {
        let previous = self.previous_files()?;
        let expected = self.expected_files();

        self.validate_paths(&previous, &expected)?;

        fs::create_dir_all(&self.root)?;

        self.validate_projections(environment)?;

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
                differences.insert(projection.relative_path().manifest_entry());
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

    fn validate_projections(
        &self,
        environment: Option<JsEnvironment>,
    ) -> Result<(), Box<dyn Error>> {
        let directory = self.create_validation_directory()?;

        let validation = (|| -> Result<(), Box<dyn Error>> {
            if self.dependencies.is_empty() {
                for projection in &self.projections {
                    projection.write(&directory)?;
                }

                TypeChecker::for_environment(environment)
                    .check(&TypeScriptValidator::new(&directory))
            } else {
                let mut common = self.root.normalized()?;

                self.common_root(&mut common)?;

                let projects = directory.join("projects");

                let staged = self.stage(&projects, &common)?;

                TypeScriptValidator::new(&staged).validate_project()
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

    fn common_root(&self, common: &mut PathBuf) -> Result<(), Box<dyn Error>> {
        let root = self.root.normalized()?;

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
        let root = self.root.normalized()?;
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

    fn expected_files(&self) -> BTreeSet<String> {
        self.projections
            .iter()
            .map(|projection| projection.relative_path().manifest_entry())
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
        let entry = path.manifest_entry();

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

        current.validate_generated_entry(true)?;

        let mut components = path.components().peekable();

        while let Some(component) = components.next() {
            current.push(component.as_os_str());

            current.validate_generated_entry(components.peek().is_some())?;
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
