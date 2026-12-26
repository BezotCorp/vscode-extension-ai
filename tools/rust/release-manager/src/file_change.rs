use std::path::PathBuf;

#[derive(Debug)]
pub(crate) enum FileChange {
    Changed(PathBuf),
    Renamed { old: PathBuf, new: PathBuf },
}
