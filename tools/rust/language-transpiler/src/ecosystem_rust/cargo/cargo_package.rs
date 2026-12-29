use std::{
    error::Error,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;

use crate::ecosystem_rust::CargoPackageKind;

pub(crate) struct CargoPackage {
    name: String,
    version: String,
    publish_registries: Option<Vec<String>>,
    kind: CargoPackageKind,
    binaries: Vec<String>,
    dependencies: Vec<PathBuf>,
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

        let mut has_library = false;
        let mut binaries = Vec::new();

        for target in targets {
            let kinds = target
                .get("kind")
                .and_then(Value::as_array)
                .ok_or("cargo target has no kind")?;

            for kind in kinds.iter().filter_map(Value::as_str) {
                match kind {
                    "lib" | "rlib" | "dylib" | "cdylib" | "staticlib" | "proc-macro" => {
                        has_library = true;
                    }

                    "bin" => {
                        let binary = target
                            .get("name")
                            .and_then(Value::as_str)
                            .ok_or("binary Cargo target has no name")?;

                        if !binaries.iter().any(|name| name == binary) {
                            binaries.push(binary.to_owned());
                        }
                    }

                    _ => {}
                }
            }
        }

        binaries.sort();

        let kind = CargoPackageKind::from_targets(has_library, !binaries.is_empty())
            .ok_or_else(|| format!("Cargo package {name} has no library or binary target"))?;

        let mut dependencies = Vec::new();

        if let Some(entries) = package.get("dependencies").and_then(Value::as_array) {
            for dependency in entries {
                if dependency
                    .get("kind")
                    .is_some_and(|kind| !kind.is_null() && kind.as_str() != Some("normal"))
                {
                    continue;
                }

                if let Some(path) = dependency.get("path").and_then(Value::as_str) {
                    dependencies.push(Path::new(path).canonicalize()?);
                }
            }
        }

        dependencies.sort();
        dependencies.dedup();

        Ok(Self {
            name,
            version,
            publish_registries,
            kind,
            binaries,
            dependencies,
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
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

    pub(crate) fn binaries(&self) -> &[String] {
        &self.binaries
    }
}
