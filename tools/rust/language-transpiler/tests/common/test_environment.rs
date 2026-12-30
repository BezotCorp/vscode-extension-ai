use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};

pub struct TestEnvironment {
    root: PathBuf,
}

#[allow(dead_code)]
impl TestEnvironment {
    pub fn prepare(arguments: &[&str]) -> Self {
        let preparer = env::var_os("TEST_ENVIRONMENT_PREPARER")
            .expect("TEST_ENVIRONMENT_PREPARER is not configured");

        let output = Command::new(preparer)
            .args(arguments)
            .output()
            .expect("cannot execute test environment preparer");

        Self::assert_success(&output);

        let root = PathBuf::from(
            String::from_utf8(output.stdout)
                .expect("invalid preparer output")
                .trim(),
        );

        assert!(root.is_absolute());
        assert!(root.is_dir());

        let environment = Self { root };

        let dependencies = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../extension/node_modules")
            .canonicalize()
            .expect("cannot locate TypeScript dependencies");

        let destination = environment.path("node_modules");

        #[cfg(unix)]
        std::os::unix::fs::symlink(&dependencies, &destination)
            .expect("cannot link TypeScript dependencies");

        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&dependencies, &destination)
            .expect("cannot link TypeScript dependencies");

        environment
    }

    pub fn build_typescript(&self, package: &str) {
        let executable = if cfg!(windows) { "tsc.cmd" } else { "tsc" };

        let executable = self
            .path("node_modules")
            .join(".bin")
            .join(executable)
            .canonicalize()
            .expect("cannot locate installed TypeScript compiler");

        let output = Command::new(executable)
            .args(["--build", "tsconfig.json"])
            .current_dir(self.path(package))
            .output()
            .expect("cannot build generated TypeScript");

        Self::assert_success(&output);
    }

    pub fn execute_node(&self, package: &str, arguments: &[&str]) -> Output {
        Command::new("node")
            .args(arguments)
            .current_dir(self.path(package))
            .output()
            .expect("cannot execute generated JavaScript")
    }

    pub fn link_generated_dependencies(&self, package: &str, available_packages: &[&str]) {
        let package_root = self.path(package);

        let manifest: Value = serde_json::from_str(&self.read(&format!("{package}/package.json")))
            .expect("cannot parse generated package manifest");

        let Some(dependencies) = manifest.get("dependencies").and_then(Value::as_object) else {
            return;
        };

        for (name, dependency) in dependencies {
            let dependency = dependency.as_str().expect("invalid generated dependency");

            assert!(
                !dependency.starts_with("link:") && !dependency.starts_with("file:"),
                "published manifests must not contain local dependency URLs",
            );

            let source = available_packages.iter().find_map(|candidate| {
                let candidate = self.path(candidate);

                let manifest: Value = serde_json::from_str(
                    &fs::read_to_string(candidate.join("package.json"))
                        .expect("cannot read dependency manifest"),
                )
                .expect("cannot parse dependency manifest");

                if manifest["name"].as_str() != Some(name.as_str()) {
                    return None;
                }

                assert_eq!(manifest["version"].as_str(), Some(dependency),);

                Some(candidate)
            });

            let Some(source) = source else {
                continue;
            };

            let source = source
                .canonicalize()
                .expect("cannot resolve generated dependency");

            let destination = package_root.join("node_modules").join(name);

            fs::create_dir_all(destination.parent().unwrap())
                .expect("cannot create generated dependency directory");

            #[cfg(unix)]
            std::os::unix::fs::symlink(&source, &destination)
                .expect("cannot link generated package");

            #[cfg(windows)]
            std::os::windows::fs::symlink_dir(&source, &destination)
                .expect("cannot link generated package");
        }
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    pub fn configure(&self, crates: &[(&str, &str)]) {
        let crates: Vec<Value> = crates
            .iter()
            .map(|(source, output)| {
                json!({
                    "source": source,
                    "output": output,
                    "runtime": "node"
                })
            })
            .collect();

        self.write(
            "language-transpiler.json",
            &serde_json::to_string_pretty(&json!({ "crates": crates }))
                .expect("cannot serialize configuration"),
        );
    }

    pub fn execute(&self, command: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_language-transpiler"))
            .arg(command)
            .arg("--config")
            .arg(self.path("language-transpiler.json"))
            .current_dir(&self.root)
            .output()
            .expect("cannot execute language transpiler")
    }

    pub fn generate(&self) {
        Self::assert_success(&self.execute("generate"));
    }

    pub fn check(&self) {
        Self::assert_success(&self.execute("check"));
    }

    pub fn assert_success(output: &Output) {
        assert!(
            output.status.success(),
            "command failed: {}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
    }

    pub fn assert_failure(output: &Output) {
        assert!(
            !output.status.success(),
            "command unexpectedly succeeded:\n{}",
            String::from_utf8_lossy(&output.stdout),
        );
    }

    pub fn assert_rejection(&self, command: &str, diagnostic: &str) {
        let output = self.execute(command);

        Self::assert_failure(&output);

        let diagnostics = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );

        assert!(diagnostics.contains(diagnostic), "{diagnostics}");
    }

    pub fn assert_script(&self, package: &str, script: &str) {
        Self::assert_success(
            &self.execute_node(package, &["--input-type=module", "--eval", script]),
        );
    }

    pub fn write(&self, relative: &str, content: &str) {
        let path = self.path(relative);

        fs::create_dir_all(path.parent().unwrap()).expect("cannot create parent directory");

        fs::write(path, content).expect("cannot write test file");
    }

    pub fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).expect("cannot read test file")
    }

    pub fn snapshot(&self, relative: &str) -> BTreeMap<PathBuf, Vec<u8>> {
        let root = self.path(relative);
        let mut files = BTreeMap::new();

        Self::collect_files(&root, &root, &mut files);

        files
    }

    fn collect_files(root: &Path, directory: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(directory).expect("cannot read snapshot directory") {
            let entry = entry.expect("cannot read directory entry");
            let path = entry.path();
            let kind = entry.file_type().expect("cannot inspect directory entry");

            if kind.is_dir() {
                Self::collect_files(root, &path, files);
            } else {
                assert!(kind.is_file());

                files.insert(
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    fs::read(path).expect("cannot read snapshot file"),
                );
            }
        }
    }
}

impl Drop for TestEnvironment {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.root) {
            eprintln!(
                "cannot remove test environment {}: {error}",
                self.root.display(),
            );
        }
    }
}
