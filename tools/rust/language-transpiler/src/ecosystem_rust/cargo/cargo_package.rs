use std::{
    collections::BTreeMap,
    error::Error,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;

use crate::ecosystem_rust::{CargoPackageKind, CargoTarget};

#[derive(Clone)]
pub(crate) struct CargoPackage {
    name: String,
    published_name: Option<String>,
    version: String,
    publish_registries: Option<Vec<String>>,
    kind: CargoPackageKind,
    binaries: Vec<String>,
    dependencies: Vec<PathBuf>,
    renames: BTreeMap<PathBuf, String>,
    targets: Vec<CargoTarget>,
}

impl CargoPackage {
    pub(crate) fn inspect(crate_root: &Path) -> Result<Self, Box<dyn Error>> {
        let manifest = crate_root.join("Cargo.toml");

        if !manifest.is_file() {
            return Err(format!("Cargo.toml not found: {}", manifest.display()).into());
        }

        let output = Command::new("cargo")
            .arg("metadata")
            .arg("--format-version")
            .arg("1")
            .arg("--no-deps")
            .arg("--locked")
            .arg("--manifest-path")
            .arg(&manifest)
            .output()
            .map_err(|error| {
                format!(
                    "cannot execute cargo metadata for {}: {error}",
                    manifest.display()
                )
            })?;

        if !output.status.success() {
            return Err(format!(
                "cargo metadata failed for {}:\n{}",
                manifest.display(),
                String::from_utf8_lossy(&output.stderr),
            )
            .into());
        }

        let metadata: Value = serde_json::from_slice(&output.stdout)?;

        let expected_manifest = manifest.canonicalize()?;

        let packages = metadata
            .get("packages")
            .and_then(Value::as_array)
            .ok_or("cargo metadata returned no packages")?;

        let package = packages
            .iter()
            .find(|package| {
                package
                    .get("manifest_path")
                    .and_then(Value::as_str)
                    .and_then(|path| Path::new(path).canonicalize().ok())
                    .map(|path| path == expected_manifest)
                    .unwrap_or(false)
            })
            .ok_or_else(|| {
                format!(
                    "cargo metadata did not return package {}",
                    expected_manifest.display()
                )
            })?;

        let name = package
            .get("name")
            .and_then(Value::as_str)
            .ok_or("cargo package has no name")?
            .to_owned();

        let version = package
            .get("version")
            .and_then(Value::as_str)
            .ok_or("Cargo package has no version")?
            .to_owned();

        let publish_registries = match package.get("publish") {
            Some(Value::Null) => None,

            Some(Value::Array(registries)) => Some(
                registries
                    .iter()
                    .map(|registry| {
                        registry
                            .as_str()
                            .map(str::to_owned)
                            .ok_or("invalid Cargo publication registry")
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            ),

            _ => return Err("invalid Cargo publication policy".into()),
        };

        let targets = package
            .get("targets")
            .and_then(Value::as_array)
            .ok_or("cargo package has no targets")?;

        let mut libraries = Vec::new();
        let mut executables = Vec::new();

        for target in targets {
            let kinds = target
                .get("kind")
                .and_then(Value::as_array)
                .ok_or("cargo target has no kind")?;

            let library = kinds.iter().filter_map(Value::as_str).any(|kind| {
                matches!(
                    kind,
                    "lib" | "rlib" | "dylib" | "cdylib" | "staticlib" | "proc-macro"
                )
            });

            let binary = kinds.iter().any(|kind| kind.as_str() == Some("bin"));

            if !library && !binary {
                continue;
            }

            let target_name = target
                .get("name")
                .and_then(Value::as_str)
                .ok_or("Cargo target has no name")?;

            let root = target
                .get("src_path")
                .and_then(Value::as_str)
                .ok_or("Cargo target has no source")?;

            let target = CargoTarget::new(target_name.to_owned(), PathBuf::from(root), binary);

            if binary {
                executables.push(target);
            } else {
                libraries.push(target);
            }
        }

        executables.sort_by(|left, right| left.name().cmp(right.name()));

        let binaries = executables
            .iter()
            .map(|target| target.name().to_owned())
            .collect::<Vec<_>>();

        let kind = CargoPackageKind::from_targets(!libraries.is_empty(), !binaries.is_empty())
            .ok_or_else(|| format!("Cargo package {name} has no library or binary target"))?;

        let mut targets = libraries;
        targets.extend(executables);

        let mut dependencies = Vec::new();
        let mut renames = BTreeMap::new();

        if let Some(entries) = package.get("dependencies").and_then(Value::as_array) {
            for dependency in entries {
                if dependency
                    .get("kind")
                    .is_some_and(|kind| !kind.is_null() && kind.as_str() != Some("normal"))
                {
                    continue;
                }

                if let Some(path) = dependency.get("path").and_then(Value::as_str) {
                    let path = Path::new(path).canonicalize()?;

                    if let Some(rename) = dependency.get("rename").and_then(Value::as_str) {
                        renames.insert(path.clone(), rename.replace('-', "_"));
                    }

                    dependencies.push(path);
                }
            }
        }

        dependencies.sort();
        dependencies.dedup();

        Ok(Self {
            name,
            published_name: None,
            version,
            publish_registries,
            kind,
            binaries,
            dependencies,
            renames,
            targets,
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn published_name(&self) -> Option<&str> {
        self.published_name.as_deref()
    }

    /*
     * The configuration may name the generated package and keep it private. It
     * never makes publishable a package Cargo keeps private.
     */
    pub(crate) fn publish_as(&mut self, name: Option<&str>, publish: Option<bool>) {
        if let Some(name) = name {
            self.published_name = Some(name.to_owned());
        }

        if publish == Some(false) {
            self.publish_registries = Some(Vec::new());
        }
    }

    pub(crate) fn version(&self) -> &str {
        &self.version
    }

    pub(crate) fn publish_registries(&self) -> Option<&[String]> {
        self.publish_registries.as_deref()
    }

    pub(crate) fn kind(&self) -> CargoPackageKind {
        self.kind
    }

    pub(crate) fn dependencies(&self) -> &[PathBuf] {
        &self.dependencies
    }

    /* The name Rust code uses for a local dependency, when Cargo renames it. */
    pub(crate) fn rename_of(&self, dependency: &Path) -> Option<&str> {
        self.renames.get(dependency).map(String::as_str)
    }

    /* The name Rust code gives the library when the dependency is not renamed. */
    pub(crate) fn library_name(&self) -> Option<String> {
        self.targets
            .iter()
            .find(|target| !target.is_binary())
            .map(|target| target.name().replace('-', "_"))
    }

    /* Only one target can be generated into a package. */
    pub(crate) fn sole_target(&self) -> Result<&CargoTarget, Box<dyn Error>> {
        match self.targets.as_slice() {
            [target] => Ok(target),

            targets => {
                let described = targets
                    .iter()
                    .map(|target| {
                        let kind = if target.is_binary() {
                            "binary"
                        } else {
                            "library"
                        };

                        format!("{kind} {} ({})", target.name(), target.root().display())
                    })
                    .collect::<Vec<_>>()
                    .join(", ");

                Err(format!(
                    "generating several Cargo targets into one package is not supported: {described}"
                )
                .into())
            }
        }
    }

    pub(crate) fn binaries(&self) -> &[String] {
        &self.binaries
    }
}
