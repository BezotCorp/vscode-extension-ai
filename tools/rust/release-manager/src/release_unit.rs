use std::path::PathBuf;

use semver::Version;

use crate::release_unit_kind::ReleaseUnitKind;

#[derive(Debug, Clone)]
pub(crate) struct ReleaseUnit {
    pub(crate) name: String,
    pub(crate) root: PathBuf,
    pub(crate) manifest: PathBuf,
    pub(crate) kind: ReleaseUnitKind,
    pub(crate) current_version: Version,
}
