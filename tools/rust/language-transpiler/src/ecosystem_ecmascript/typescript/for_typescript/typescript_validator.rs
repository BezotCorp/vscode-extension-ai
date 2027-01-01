use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::{generated_path::GeneratedPath, projection::Projection};

pub(crate) struct TypeScriptValidator<'a> {
    package_root: &'a Path,
}

impl<'a> TypeScriptValidator<'a> {
    pub(crate) fn new(package_root: &'a Path) -> Self {
        Self { package_root }
    }

    pub(crate) fn validate_project(&self) -> Result<(), Box<dyn Error>> {
        let executable = self
            .find_tsc()
            .ok_or("TypeScript validation requires an existing tsc executable")?;

        self.report_compiler(&executable)?;

        let output = Command::new(executable)
            .arg("--build")
            .arg("tsconfig.json")
            .current_dir(self.package_root)
            .output()?;

        if output.status.success() {
            return Ok(());
        }

        Err(format!(
            "generated TypeScript project validation failed:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        )
        .into())
    }

    pub(crate) fn check_with_tsc(&self) -> Result<(), Box<dyn Error>> {
        let executable = self.find_tsc().ok_or(
            "TypeScript validation requires tsc, but no existing tsc executable was found",
        )?;

        self.report_compiler(&executable)?;

        let output = Command::new(executable)
            .arg("--project")
            .arg("tsconfig.json")
            .arg("--noEmitOnError")
            .current_dir(self.package_root)
            .output()
            .map_err(|error| {
                format!(
                    "cannot execute tsc for {}: {error}",
                    self.package_root.display(),
                )
            })?;

        if output.status.success() {
            return Ok(());
        }

        Err(format!(
            "generated TypeScript failed tsc validation:\n{}{}",
            String::from_utf8_lossy(&output.stdout,),
            String::from_utf8_lossy(&output.stderr,),
        )
        .into())
    }

    pub(crate) fn check_with_deno(&self) -> Result<(), Box<dyn Error>> {
        self.check_deno_entry(&Path::new("src").join("index.ts"))
    }

    pub(crate) fn check_deno_entry(&self, entry: &Path) -> Result<(), Box<dyn Error>> {
        let configuration = if entry.starts_with("src/deno") {
            self.package_root.join("tsconfig.deno.json")
        } else {
            self.package_root.join("tsconfig.json")
        };

        let mut imports = BTreeMap::new();
        let mut visited = BTreeSet::new();

        self.collect_deno_imports(&configuration, &mut imports, &mut visited)?;

        let deno_configuration = ".language-transpiler-deno.json";

        Projection::new(
            deno_configuration,
            serde_json::to_string_pretty(&json!({
                "imports": imports,
                "nodeModulesDir": "none"
            }))?,
        )
        .write(self.package_root)?;

        let output = Command::new("deno")
            .arg("check")
            .arg("--config")
            .arg(deno_configuration)
            .arg("--no-lock")
            .arg("--cached-only")
            .arg(entry)
            .current_dir(self.package_root)
            .output()
            .map_err(|error| {
                format!("Deno TypeScript validation requires an existing deno executable: {error}")
            })?;

        if output.status.success() {
            return Ok(());
        }

        Err(format!(
            "generated TypeScript failed deno check:\n{}{}",
            String::from_utf8_lossy(&output.stdout,),
            String::from_utf8_lossy(&output.stderr,),
        )
        .into())
    }

    fn collect_deno_imports(
        &self,
        configuration: &Path,
        imports: &mut BTreeMap<String, String>,
        visited: &mut BTreeSet<PathBuf>,
    ) -> Result<(), Box<dyn Error>> {
        let configuration = configuration.canonicalize()?;

        if !visited.insert(configuration.clone()) {
            return Ok(());
        }

        let directory = configuration
            .parent()
            .ok_or("TypeScript configuration has no parent")?;

        let content: Value = serde_json::from_str(&fs::read_to_string(&configuration)?)?;

        let source = directory.join(
            content["compilerOptions"]["rootDir"]
                .as_str()
                .ok_or("Deno validation requires a TypeScript source directory")?,
        );

        let manifest: Value =
            serde_json::from_str(&fs::read_to_string(directory.join("package.json"))?)?;

        let name = manifest["name"]
            .as_str()
            .ok_or("generated package has no name")?;

        let entry = self
            .package_root
            .relative_path_to(&source.join("index.ts"))?;

        Self::insert_deno_import(imports, name.to_owned(), entry)?;

        self.collect_deno_source_imports(&source, imports)?;

        if let Some(references) = content["references"].as_array() {
            for reference in references {
                let relative = reference["path"]
                    .as_str()
                    .ok_or("invalid TypeScript project reference")?;

                let mut dependency = directory.join(relative);

                if dependency.is_dir() {
                    dependency = dependency.join("tsconfig.json");
                }

                self.collect_deno_imports(&dependency, imports, visited)?;
            }
        }

        Ok(())
    }

    fn collect_deno_source_imports(
        &self,
        directory: &Path,
        imports: &mut BTreeMap<String, String>,
    ) -> Result<(), Box<dyn Error>> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;

            if kind.is_dir() {
                self.collect_deno_source_imports(&path, imports)?;

                continue;
            }

            if !kind.is_file() || path.extension().and_then(|value| value.to_str()) != Some("ts") {
                continue;
            }

            let javascript = path.with_extension("js");

            let key = self.package_root.relative_path_to(&javascript)?;

            let value = self.package_root.relative_path_to(&path)?;

            Self::insert_deno_import(imports, key, value)?;
        }

        Ok(())
    }

    fn insert_deno_import(
        imports: &mut BTreeMap<String, String>,
        key: String,
        value: String,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(previous) = imports.insert(key.clone(), value.clone())
            && previous != value
        {
            return Err(format!("conflicting Deno import mapping: {key}").into());
        }

        Ok(())
    }

    fn report_compiler(&self, executable: &Path) -> Result<(), Box<dyn Error>> {
        eprintln!(
            "TypeScript compiler: {} (project: {})",
            executable.display(),
            self.package_root.display(),
        );

        let version = Command::new(executable)
            .arg("--version")
            .current_dir(self.package_root)
            .output()?;

        eprintln!(
            "TypeScript compiler version: {}{}",
            String::from_utf8_lossy(&version.stdout),
            String::from_utf8_lossy(&version.stderr),
        );

        Ok(())
    }

    fn find_tsc(&self) -> Option<PathBuf> {
        let executable = if cfg!(windows) { "tsc.cmd" } else { "tsc" };

        let mut current = Some(self.package_root);

        while let Some(directory) = current {
            let candidate = directory.join("node_modules").join(".bin").join(executable);

            if candidate.is_file()
                && let Ok(absolute) = candidate.canonicalize()
            {
                return Some(absolute);
            }

            current = directory.parent();
        }

        env::var_os("PATH").and_then(|path| {
            env::split_paths(&path)
                .map(|directory| directory.join(executable))
                .find_map(|candidate| {
                    if !candidate.is_file() {
                        return None;
                    }

                    candidate.canonicalize().ok()
                })
        })
    }
}
