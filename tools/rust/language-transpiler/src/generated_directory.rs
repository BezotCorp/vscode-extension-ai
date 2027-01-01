use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
    rc::Rc,
};

use crate::{generated_path::GeneratedPath, projection::Projection};

pub(crate) struct GeneratedDirectory {
    root: PathBuf,
    projections: Vec<Projection>,
    validation_projections: Vec<Projection>,
    dependencies: Vec<Rc<GeneratedDirectory>>,
    allowed_path: fn(&Path) -> bool,
}

impl GeneratedDirectory {
    const MANIFEST: &'static str = ".language-transpiler-files";

    pub(crate) fn new(
        root: impl Into<PathBuf>,
        projections: Vec<Projection>,
        validation_projections: Vec<Projection>,
        dependencies: Vec<Rc<GeneratedDirectory>>,
        allowed_path: fn(&Path) -> bool,
    ) -> Self {
        Self {
            root: root.into(),
            projections,
            validation_projections,
            dependencies,
            allowed_path,
        }
    }

    pub(crate) fn prepare(
        &self,
        validate: impl FnOnce(&Path, bool) -> Result<(), Box<dyn Error>>,
    ) -> Result<Vec<Projection>, Box<dyn Error>> {
        self.validate_destination()?;

        let projections = self.compile_projections(validate)?;
        let previous = self.previous_files()?;
        let expected = Self::expected_files_for(&projections);

        self.validate_paths(&previous, &expected, &projections)?;

        Ok(projections)
    }

    pub(crate) fn write_prepared(
        &self,
        projections: Vec<Projection>,
    ) -> Result<(), Box<dyn Error>> {
        let previous = self.previous_files()?;
        let expected = Self::expected_files_for(&projections);

        self.validate_paths(&previous, &expected, &projections)?;

        fs::create_dir_all(&self.root)?;

        self.validate_paths(&previous, &expected, &projections)?;

        // Keep ownership of both existing and planned projections until
        // generation completes, so an interrupted generation can be retried.
        let pending = previous.union(&expected).cloned().collect::<BTreeSet<_>>();

        self.write_manifest(&Self::render_manifest(&pending))?;

        let mut written = 0usize;
        let mut unchanged = 0usize;
        let mut removed = 0usize;

        for projection in &projections {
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

        self.write_manifest(&Self::render_manifest(&expected))?;

        eprintln!(
            "language-transpiler: {} written, {} unchanged, {} removed.",
            written, unchanged, removed,
        );

        Ok(())
    }

    pub(crate) fn check(
        &self,
        validate: impl FnOnce(&Path, bool) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        self.validate_destination()?;

        let projections = self.compile_projections(validate)?;
        let previous = self.previous_files()?;
        let expected = Self::expected_files_for(&projections);

        self.validate_paths(&previous, &expected, &projections)?;

        let mut differences = BTreeSet::new();

        for projection in &projections {
            if let Some(diagnostic) = projection.synchronization_diagnostic(&self.root) {
                differences.insert(diagnostic);
            }
        }

        for stale in previous.difference(&expected) {
            if self.root.join(stale).is_file() {
                differences.insert(stale.clone());
            }
        }

        let manifest_path = self.root.join(Self::MANIFEST);

        if fs::read_to_string(&manifest_path).ok().as_deref()
            != Some(&Self::render_manifest(&expected))
        {
            differences.insert(Self::MANIFEST.to_owned());
        }

        if differences.is_empty() {
            eprintln!("language-transpiler: generated output is synchronized.");
            return Ok(());
        }

        Err(format!(
            "generated output is not synchronized:\n{}",
            differences
                .into_iter()
                .map(|path| format!("  {path}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
        .into())
    }

    pub(crate) fn projections(&self) -> &[Projection] {
        &self.projections
    }

    fn compile_projections(
        &self,
        validate: impl FnOnce(&Path, bool) -> Result<(), Box<dyn Error>>,
    ) -> Result<Vec<Projection>, Box<dyn Error>> {
        let directory = self.create_validation_directory()?;

        let validation = (|| -> Result<Vec<Projection>, Box<dyn Error>> {
            let staged = if self.dependencies.is_empty() {
                self.stage_projections(&directory)?;

                validate(&directory, false)?;

                directory.clone()
            } else {
                let mut common = self.root.normalized()?;

                self.common_root(&mut common)?;

                let projects = directory.join("projects");
                let mut staged_directories = BTreeSet::new();

                let staged = self.stage(&projects, &common, &mut staged_directories)?;

                validate(&staged, true)?;

                staged
            };

            let mut projections = self.projections.clone();

            Self::collect_compiled_files(&staged, &staged.join("dist"), &mut projections)?;

            if projections.len() == self.projections.len() {
                return Err("TypeScript compilation produced no distributable files".into());
            }

            projections.sort_by(|left, right| left.relative_path().cmp(right.relative_path()));

            Ok(projections)
        })();

        let cleanup = fs::remove_dir_all(&directory);

        match (validation, cleanup) {
            (Ok(projections), Ok(())) => Ok(projections),
            (Err(error), Ok(())) => Err(error),
            (Ok(_), Err(error)) => Err(format!(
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

    fn collect_compiled_files(
        root: &Path,
        directory: &Path,
        projections: &mut Vec<Projection>,
    ) -> Result<(), Box<dyn Error>> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;

            if kind.is_symlink() {
                return Err(format!(
                    "unexpected symbolic link in compiler output: {}",
                    path.display(),
                )
                .into());
            }

            if kind.is_dir() {
                Self::collect_compiled_files(root, &path, projections)?;
                continue;
            }

            if !kind.is_file() {
                return Err(format!("unexpected compiler output: {}", path.display(),).into());
            }

            if path
                .extension()
                .is_some_and(|extension| extension == "tsbuildinfo")
                || path.file_name().is_some_and(|name| name == ".tsbuildinfo")
            {
                continue;
            }

            let relative = path.strip_prefix(root)?;

            projections.push(Projection::new(
                relative.to_path_buf(),
                fs::read_to_string(&path)?,
            ));
        }

        Ok(())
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

    fn stage(
        &self,
        directory: &Path,
        common: &Path,
        staged: &mut BTreeSet<PathBuf>,
    ) -> Result<PathBuf, Box<dyn Error>> {
        let root = self.root.normalized()?;
        let target = directory.join(root.strip_prefix(common)?);

        if staged.contains(&root) {
            return Ok(target);
        }

        fs::create_dir_all(&target)?;

        for dependency in &self.dependencies {
            dependency.stage(directory, common, staged)?;
        }

        self.stage_projections(&target)?;

        staged.insert(root);

        Ok(target)
    }

    pub(crate) fn dependencies(&self) -> &[Rc<GeneratedDirectory>] {
        &self.dependencies
    }

    /* The files written together must not replace one another. */
    fn validate_projections(&self) -> Result<(), Box<dyn Error>> {
        let mut entries = BTreeSet::new();

        /* A validation projection may replace a projection of the same path. */
        for projections in [&self.projections, &self.validation_projections] {
            let mut listed = BTreeSet::new();

            for projection in projections {
                self.validate_generated_name(projection.relative_path())?;

                let entry = projection.relative_path().manifest_entry();

                if !listed.insert(entry.clone()) {
                    return Err(format!("duplicate generated path: {entry}").into());
                }

                entries.insert(entry);
            }
        }

        Self::validate_portability(entries.iter())
    }

    fn stage_projections(&self, target: &Path) -> Result<(), Box<dyn Error>> {
        self.validate_projections()?;

        for projection in &self.projections {
            if !self
                .validation_projections
                .iter()
                .any(|replacement| replacement.relative_path() == projection.relative_path())
            {
                projection.write(target)?;
            }
        }

        for projection in &self.validation_projections {
            projection.write(target)?;
        }

        Ok(())
    }

    fn create_validation_directory(&self) -> Result<PathBuf, Box<dyn Error>> {
        let process_id = std::process::id();

        let mut parent = if self.dependencies.is_empty() && self.root.is_dir() {
            self.root.as_path()
        } else {
            self.root
                .parent()
                .ok_or("generated directory has no parent")?
        };

        while !parent.is_dir() {
            parent = parent
                .parent()
                .ok_or("cannot locate validation directory parent")?;
        }

        for index in 0..1024 {
            let directory = parent.join(format!(
                ".language-transpiler-validation-{process_id}-{index}"
            ));

            match fs::create_dir(&directory) {
                Ok(()) => return Ok(directory),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }

        Err("cannot allocate a validation directory".into())
    }

    fn expected_files(&self) -> BTreeSet<String> {
        Self::expected_files_for(&self.projections)
    }

    fn expected_files_for(projections: &[Projection]) -> BTreeSet<String> {
        projections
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

            if line.contains('\\') {
                return Err(format!("ambiguous path separator in generated path: {line}").into());
            }

            self.validate_generated_path(Path::new(line))?;

            if !files.insert(line.to_owned()) {
                return Err(format!("duplicate generated path: {line}").into());
            }
        }

        Ok(files)
    }

    fn validate_paths(
        &self,
        previous: &BTreeSet<String>,
        expected: &BTreeSet<String>,
        projections: &[Projection],
    ) -> Result<(), Box<dyn Error>> {
        self.validate_path(Path::new(Self::MANIFEST))?;

        if expected.len() != projections.len() {
            return Err("duplicate generated projection paths".into());
        }

        for path in previous.union(expected) {
            self.validate_generated_path(Path::new(path))?;
        }

        Self::validate_portability(previous.union(expected))?;

        for projection in projections {
            let path = projection.relative_path();
            let entry = path.manifest_entry();

            self.validate_disk_case(path, previous)?;

            /* Identical content does not make a file ours. */
            if !previous.contains(&entry) && self.root.join(path).exists() {
                return Err(format!(
                    "refusing to overwrite unmanaged file: {}",
                    self.root.join(path).display(),
                )
                .into());
            }
        }

        Ok(())
    }

    /*
     * Every path component must keep one spelling and one kind on a file
     * system that ignores case.
     */
    fn validate_portability<'a>(
        paths: impl Iterator<Item = &'a String>,
    ) -> Result<(), Box<dyn Error>> {
        let mut components = BTreeMap::<String, (String, bool)>::new();

        for path in paths {
            let mut prefix = String::new();
            let mut names = path.split('/').peekable();

            while let Some(name) = names.next() {
                if !prefix.is_empty() {
                    prefix.push('/');
                }

                prefix.push_str(name);

                let file = names.peek().is_none();

                if let Some((spelling, previous_file)) =
                    components.insert(prefix.to_lowercase(), (prefix.clone(), file))
                    && (spelling != prefix || previous_file != file)
                {
                    return Err(format!("conflicting generated path: {path}").into());
                }
            }
        }

        Ok(())
    }

    /* An unmanaged entry differing only by case would be overwritten elsewhere. */
    fn validate_disk_case(
        &self,
        path: &Path,
        previous: &BTreeSet<String>,
    ) -> Result<(), Box<dyn Error>> {
        let mut directory = self.root.clone();
        let mut relative = PathBuf::new();

        for component in path.components() {
            let name = component.as_os_str();
            let portable = name.to_string_lossy().to_lowercase();

            let entries = match fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(error.into()),
            };

            for entry in entries {
                let existing = entry?.file_name();

                if existing == name || existing.to_string_lossy().to_lowercase() != portable {
                    continue;
                }

                let existing = relative.join(&existing).manifest_entry();

                let managed = previous.iter().any(|managed| {
                    managed == &existing || managed.starts_with(&format!("{existing}/"))
                });

                if !managed {
                    return Err(format!(
                        "generated path {} conflicts with existing entry {existing}",
                        path.display(),
                    )
                    .into());
                }
            }

            directory.push(name);
            relative.push(name);
        }

        Ok(())
    }

    fn validate_generated_path(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        self.validate_generated_name(path)?;
        self.validate_path(path)
    }

    fn validate_generated_name(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        /* On Unix a backslash is a file name, but reads as a separator. */
        if cfg!(unix) && path.as_os_str().to_string_lossy().contains('\\') {
            return Err(format!(
                "ambiguous path separator in generated path: {}",
                path.display(),
            )
            .into());
        }

        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(format!("unsafe generated path: {}", path.display()).into());
        }

        let entry = path.manifest_entry();

        if entry.split('/').any(|component| {
            component.is_empty()
                || component == "."
                || component == ".."
                || component.ends_with(['.', ' '])
                || component.chars().any(|character| {
                    character.is_control()
                        || matches!(character, ':' | '<' | '>' | '"' | '|' | '?' | '*')
                })
                || {
                    let stem = component
                        .split('.')
                        .next()
                        .unwrap_or_default()
                        .to_ascii_uppercase();

                    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                        || stem.strip_prefix("COM").is_some_and(|suffix| {
                            matches!(
                                suffix,
                                "1" | "2"
                                    | "3"
                                    | "4"
                                    | "5"
                                    | "6"
                                    | "7"
                                    | "8"
                                    | "9"
                                    | "¹"
                                    | "²"
                                    | "³"
                            )
                        })
                        || stem.strip_prefix("LPT").is_some_and(|suffix| {
                            matches!(
                                suffix,
                                "1" | "2"
                                    | "3"
                                    | "4"
                                    | "5"
                                    | "6"
                                    | "7"
                                    | "8"
                                    | "9"
                                    | "¹"
                                    | "²"
                                    | "³"
                            )
                        })
                }
        }) {
            return Err(format!("invalid generated path: {entry}").into());
        }

        if !(self.allowed_path)(path) {
            return Err(format!("invalid generated path: {}", path.display()).into());
        }

        Ok(())
    }

    fn validate_path(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        if path.as_os_str().is_empty()
            || path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(format!("unsafe generated path: {}", path.display()).into());
        }

        self.root.validate_directory_ancestors()?;

        let mut current = self.root.clone();

        let mut components = path.components().peekable();

        while let Some(component) = components.next() {
            current.push(component.as_os_str());

            current.validate_generated_entry(components.peek().is_some())?;
        }

        Ok(())
    }

    fn render_manifest(files: &BTreeSet<String>) -> String {
        if files.is_empty() {
            String::new()
        } else {
            format!("{}\n", files.iter().cloned().collect::<Vec<_>>().join("\n"))
        }
    }

    fn write_manifest(&self, content: &str) -> Result<(), Box<dyn Error>> {
        let path = self.root.join(Self::MANIFEST);

        if fs::read_to_string(&path).ok().as_deref() != Some(content) {
            Projection::replace_file(&path, content)?;
        }

        Ok(())
    }

    pub(crate) fn validate_destination(&self) -> Result<(), Box<dyn Error>> {
        self.validate_paths(
            &self.previous_files()?,
            &self.expected_files(),
            &self.projections,
        )
    }
}
