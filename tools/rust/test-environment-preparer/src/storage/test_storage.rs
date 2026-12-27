use std::{
    env,
    error::Error,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) struct TestStorage {
    path: PathBuf,
    persisted: bool,
}

impl TestStorage {
    pub(crate) fn create() -> Result<Self, Box<dyn Error>> {
        let root = Self::root()?.canonicalize()?;

        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();

        for index in 0..1024 {
            let path = root.join(format!(
                "test-environment-{}-{timestamp}-{index}",
                process::id(),
            ));

            match fs::create_dir(&path) {
                Ok(()) => {
                    return Ok(Self {
                        path,
                        persisted: false,
                    });
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }

        Err("cannot allocate a unique test environment".into())
    }

    fn root() -> Result<PathBuf, Box<dyn Error>> {
        if let Some(path) = env::var_os("TEST_RAM_ROOT") {
            let path = PathBuf::from(path);

            if !path.is_absolute() || !path.is_dir() {
                return Err("invalid TEST_RAM_ROOT directory".into());
            }

            return Ok(path);
        }

        if cfg!(target_os = "linux") {
            let mounts = fs::read_to_string("/proc/self/mountinfo")?;

            let available = mounts.lines().any(|line| {
                let Some((mount, filesystem)) = line.split_once(" - ") else {
                    return false;
                };

                mount.split_whitespace().nth(4) == Some("/dev/shm")
                    && filesystem.split_whitespace().next() == Some("tmpfs")
            });

            if available {
                return Ok(PathBuf::from("/dev/shm"));
            }
        }

        if env::var_os("CI").is_some() {
            if let Some(path) = env::var_os("RUNNER_TEMP") {
                return Ok(PathBuf::from(path));
            }

            return Ok(env::temp_dir());
        }

        Err("no RAM storage available; configure TEST_RAM_ROOT".into())
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn persist(mut self) -> PathBuf {
        self.persisted = true;
        self.path.clone()
    }
}

impl Drop for TestStorage {
    fn drop(&mut self) {
        if !self.persisted
            && let Err(error) = fs::remove_dir_all(&self.path)
        {
            eprintln!(
                "cannot remove test environment {}: {error}",
                self.path.display(),
            );
        }
    }
}
