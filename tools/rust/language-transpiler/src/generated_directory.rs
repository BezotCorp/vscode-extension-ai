use std::{collections::BTreeSet, error::Error, fs, path::PathBuf};

use crate::projection::Projection;

pub(crate) struct GeneratedDirectory {
    root: PathBuf,
    projections: Vec<Projection>,
}

impl GeneratedDirectory {
    const MANIFEST: &'static str = ".language-transpiler-files";

    pub(crate) fn new(root: impl Into<PathBuf>, projections: Vec<Projection>) -> Self {
        Self {
            root: root.into(),
            projections,
        }
    }

    pub(crate) fn generate(&self) -> Result<(), Box<dyn Error>> {
        fs::create_dir_all(&self.root)?;

        let previous = self.previous_files()?;
        let expected = self.expected_files();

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

        let mut differences = BTreeSet::new();

        for projection in &self.projections {
            if !projection.synchronized(&self.root) {
                differences.insert(projection.relative_path().display().to_string());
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

    fn expected_files(&self) -> BTreeSet<String> {
        self.projections
            .iter()
            .map(|projection| projection.relative_path().display().to_string())
            .collect()
    }

    fn previous_files(&self) -> Result<BTreeSet<String>, Box<dyn Error>> {
        let path = self.root.join(Self::MANIFEST);

        if !path.exists() {
            return Ok(BTreeSet::new());
        }

        Ok(fs::read_to_string(path)?
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToOwned::to_owned)
            .collect())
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
