#![cfg(target_os = "linux")]

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const PACKAGES: [&str; 2] = [
    "example-linux-x64-1.0.0.vsix",
    "example-win32-x64-1.0.0.vsix",
];

struct Release {
    root: PathBuf,
    repository: PathBuf,
    commit: String,
}

impl Release {
    fn prepare() -> Self {
        let preparer = env::var_os("TEST_ENVIRONMENT_PREPARER")
            .expect("TEST_ENVIRONMENT_PREPARER is not configured");

        let output = Command::new(preparer)
            .args(["release", "publication"])
            .output()
            .expect("cannot execute test environment preparer");

        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        let root = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());

        let mut release = Self {
            root,
            repository: PathBuf::new(),
            commit: String::new(),
        };

        let preparer = env::var_os("STANDARDIZER_PREPARE_TEST_REPOSITORY")
            .expect("STANDARDIZER_PREPARE_TEST_REPOSITORY is not configured");

        let output = Command::new(preparer)
            .args(["--initiate", "tracked", "--no-cargo"])
            .env("TMPDIR", &release.root)
            .output()
            .expect("cannot execute Standardizer repository preparer");

        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        release.repository = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());

        assert!(release.repository.starts_with(&release.root));
        assert_ne!(release.repository, release.root);

        // Add the prepared publication files to the isolated Git repository.
        for directory in ["extension", ".github"] {
            fs::rename(
                release.root.join(directory),
                release.repository.join(directory),
            )
            .unwrap();
        }

        release.git(&["add", "--", "extension", ".github"]);

        release.git(&["commit", "--quiet", "-m", "chore: 1.0.0"]);

        release.commit = release.git(&["rev-parse", "HEAD"]);

        // The workflow fetches tags from origin. Derive a local remote from
        // the prepared repository instead of initializing another repository.
        release.git(&[
            "clone",
            "--quiet",
            "--bare",
            "--template=",
            ".",
            "../origin.git",
        ]);

        release.git(&["remote", "add", "origin", "../origin.git"]);

        release
    }

    fn command(&self, executable: &str) -> Command {
        let mut command = Command::new(executable);

        command.current_dir(&self.repository);

        for (key, _) in env::vars_os() {
            if key.to_string_lossy().starts_with("GIT_") {
                command.env_remove(key);
            }
        }

        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                self.repository.join(".git/test-global-config"),
            )
            .env("GIT_ALLOW_PROTOCOL", "file")
            .env("LC_ALL", "C");

        command
    }

    fn git(&self, arguments: &[&str]) -> String {
        let output = self
            .command("git")
            .args(arguments)
            .output()
            .expect("cannot execute git");

        assert!(
            output.status.success(),
            "git {arguments:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn tag(&self, target: &str) {
        self.git(&["tag", "v1.0.0", target]);
        self.git(&["push", "origin", "refs/tags/v1.0.0"]);
    }

    fn build(&self, build: &str) {
        for package in PACKAGES {
            let target = package
                .trim_start_matches("example-")
                .trim_end_matches("-1.0.0.vsix");

            fs::copy(
                self.root.join(format!("builds/{build}/{target}.bin")),
                self.repository.join("extension").join(package),
            )
            .unwrap();
        }
    }

    fn execute(&self, script: &str, failure: &str) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../scripts/github")
            .join(script);

        // Execute the prepared substitutes through Bash, including on RAM
        // filesystems mounted with noexec. Never fall back to real registries.
        self.command("bash")
            .arg("-c")
            .arg(
                r#"
                gh() {
                    bash "$FAKE_ROOT/bin/gh" "$@"
                }

                pnpm() {
                    bash "$FAKE_ROOT/bin/pnpm" "$@"
                }

                export -f gh pnpm
                exec bash "$1"
                "#,
            )
            .arg("publication-test")
            .arg(script)
            .env_remove("BASH_ENV")
            .env("FAKE_ROOT", &self.root)
            .env("FAIL_PUBLICATION", failure)
            .env("GITHUB_REPOSITORY", "example/example")
            .env("RELEASE_VERSION", "1.0.0")
            .env("RELEASE_SOURCE_SHA", &self.commit)
            .output()
            .expect("cannot execute the publication script")
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.root.join(path)).ok()
    }
}

impl Drop for Release {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.root) {
            eprintln!(
                "cannot remove test environment {}: {error}",
                self.root.display()
            );
        }
    }
}

#[test]
fn resumed_publication_sends_the_packages_stored_by_the_first_run() {
    let release = Release::prepare();

    release.tag(&release.commit);
    release.build("first");

    let published = release.execute("publish-extension.sh", "");

    assert!(
        published.status.success(),
        "{}",
        String::from_utf8_lossy(&published.stderr)
    );

    assert!(release.read("github/published").is_some());

    for package in PACKAGES {
        assert_eq!(release.read(&format!("vsce/{package}")), None);
        assert_eq!(release.read(&format!("ovsx/{package}")), None);
    }

    let interrupted = release.execute(
        "distribute-extension.sh",
        "ovsx:example-win32-x64-1.0.0.vsix",
    );

    assert!(!interrupted.status.success());

    assert!(String::from_utf8_lossy(&interrupted.stderr).contains("registry unavailable"));

    assert!(release.read("vsce/example-linux-x64-1.0.0.vsix").is_some());
    assert!(release.read("vsce/example-win32-x64-1.0.0.vsix").is_some());
    assert!(release.read("ovsx/example-linux-x64-1.0.0.vsix").is_some());
    assert_eq!(release.read("ovsx/example-win32-x64-1.0.0.vsix"), None);

    // Change the local packages. Distribution must use the official
    // GitHub Release rather than these local files.
    release.build("second");

    let resumed = release.execute("distribute-extension.sh", "");

    assert!(
        resumed.status.success(),
        "{}",
        String::from_utf8_lossy(&resumed.stderr)
    );

    for package in PACKAGES {
        let stored = release.read(&format!("github/assets/{package}")).unwrap();

        assert!(stored.starts_with("first build"));

        let local = fs::read_to_string(release.repository.join("extension").join(package)).unwrap();

        assert!(local.starts_with("second build"));
        assert_ne!(local, stored);

        for registry in ["vsce", "ovsx"] {
            assert_eq!(
                release.read(&format!("{registry}/{package}")),
                Some(stored.clone())
            );
        }
    }

    assert!(release.read("github/published").is_some());

    assert_eq!(
        release.git(&["rev-parse", "refs/tags/v1.0.0^{commit}"]),
        release.commit
    );
}

#[test]
fn tag_of_another_commit_is_refused_before_publication() {
    let release = Release::prepare();

    release.tag("HEAD^");
    release.build("first");

    let refused = release.execute("publish-extension.sh", "");

    assert!(!refused.status.success());

    assert!(
        String::from_utf8_lossy(&refused.stdout)
            .contains("Release tag points to an unexpected commit.")
    );

    assert_eq!(release.read("github/target"), None);
    assert_eq!(release.read("github/published"), None);

    for package in PACKAGES {
        assert_eq!(release.read(&format!("github/assets/{package}")), None);
        assert_eq!(release.read(&format!("vsce/{package}")), None);
        assert_eq!(release.read(&format!("ovsx/{package}")), None);
    }
}
