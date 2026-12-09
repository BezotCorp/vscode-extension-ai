use std::path::{Path, PathBuf};

use crate::release_unit::ReleaseUnit;
use crate::relevant_change::RelevantChange;
use crate::version_bump::VersionBump;

#[derive(Debug)]
pub(crate) struct ReleaseUnitHistory {
    unit: ReleaseUnit,
    historical_root: PathBuf,
    historical_manifest: PathBuf,
    baseline: Option<String>,
    bump: VersionBump,
    changes: Vec<RelevantChange>,
}

impl ReleaseUnitHistory {
    pub(crate) fn new(unit: ReleaseUnit) -> Self {
        Self {
            historical_root: unit.root().to_path_buf(),
            historical_manifest: unit.manifest().to_path_buf(),
            unit,
            baseline: None,
            bump: VersionBump::None,
            changes: Vec::new(),
        }
    }

    pub(crate) fn unit(&self) -> &ReleaseUnit {
        &self.unit
    }

    pub(crate) fn historical_root(&self) -> &Path {
        &self.historical_root
    }

    pub(crate) fn historical_manifest(&self) -> &Path {
        &self.historical_manifest
    }

    pub(crate) fn baseline(&self) -> Option<&str> {
        self.baseline.as_deref()
    }

    pub(crate) fn bump(&self) -> VersionBump {
        self.bump
    }

    pub(crate) fn changes(&self) -> &[RelevantChange] {
        &self.changes
    }

    pub(crate) fn is_open(&self) -> bool {
        self.baseline.is_none()
    }

    pub(crate) fn register_change(&mut self, change: RelevantChange) {
        self.bump = self.bump.max(change.bump());
        self.changes.push(change);
    }

    pub(crate) fn close_at(&mut self, commit: String) {
        self.baseline = Some(commit);
    }

    pub(crate) fn move_to_parent_manifest(&mut self, manifest: PathBuf) {
        self.historical_root = manifest.parent().map(PathBuf::from).unwrap_or_default();

        self.historical_manifest = manifest;
    }

    pub(crate) fn finish(&mut self) {
        self.changes.reverse();
    }
}
