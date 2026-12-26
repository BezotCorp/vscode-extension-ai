use std::path::{Path, PathBuf};

use semver::Version;

use crate::release_unit_kind::ReleaseUnitKind;

#[derive(Debug, Clone)]
pub(crate) struct ReleaseUnit {
    name: String,
    root: PathBuf,
    manifest: PathBuf,
    kind: ReleaseUnitKind,
    current_version: Version,
}

impl ReleaseUnit {
    pub(crate) fn new(
        name: String,
        root: PathBuf,
        manifest: PathBuf,
        kind: ReleaseUnitKind,
        current_version: Version,
    ) -> Self {
        Self {
            name,
            root,
            manifest,
            kind,
            current_version,
        }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn manifest(&self) -> &Path {
        &self.manifest
    }

    pub(crate) fn kind(&self) -> ReleaseUnitKind {
        self.kind
    }

    pub(crate) fn current_version(&self) -> &Version {
        &self.current_version
    }
}
