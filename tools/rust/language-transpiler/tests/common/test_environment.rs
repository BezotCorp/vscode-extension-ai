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
                    "runtime": "node",
                    "publish": false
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
