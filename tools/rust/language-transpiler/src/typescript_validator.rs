use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
    process::Command,
};

use crate::typescript_runtime::TypeScriptRuntime;

pub(crate) struct TypeScriptValidator;

impl TypeScriptValidator {
    pub(crate) fn validate(
        package_root: &Path,
        runtime: TypeScriptRuntime,
    ) -> Result<(), Box<dyn Error>> {
        match runtime {
            TypeScriptRuntime::Deno => Self::validate_deno(package_root),

            TypeScriptRuntime::Node
            | TypeScriptRuntime::Bun
            | TypeScriptRuntime::Browser
            | TypeScriptRuntime::Generic => Self::validate_tsc(package_root),
        }
    }

    pub(crate) fn validate_project(package_root: &Path) -> Result<(), Box<dyn Error>> {
        let executable = Self::find_tsc(package_root)
            .ok_or("TypeScript validation requires an existing tsc executable")?;

        let output = Command::new(executable)
            .arg("--build")
            .arg("tsconfig.json")
            .current_dir(package_root)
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

    fn validate_tsc(package_root: &Path) -> Result<(), Box<dyn Error>> {
        let executable = Self::find_tsc(package_root).ok_or(
            "TypeScript validation requires tsc, but no existing tsc executable was found",
        )?;

        let output = Command::new(executable)
            .arg("--project")
            .arg("tsconfig.json")
            .arg("--noEmit")
            .current_dir(package_root)
            .output()
            .map_err(|error| {
                format!("cannot execute tsc for {}: {error}", package_root.display(),)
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

    fn validate_deno(package_root: &Path) -> Result<(), Box<dyn Error>> {
        let entry = Path::new("src").join("index.ts");

        let output = Command::new("deno")
            .arg("check")
            .arg(&entry)
            .current_dir(package_root)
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

    fn find_tsc(package_root: &Path) -> Option<PathBuf> {
        let executable = if cfg!(windows) { "tsc.cmd" } else { "tsc" };

        let mut current = Some(package_root);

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
