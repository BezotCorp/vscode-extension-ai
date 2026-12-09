use std::path::PathBuf;

use crate::release_unit::ReleaseUnit;
use crate::relevant_change::RelevantChange;
use crate::version_bump::VersionBump;

#[derive(Debug)]
pub(crate) struct ReleaseUnitHistory {
    pub(crate) unit: ReleaseUnit,
    pub(crate) historical_root: PathBuf,
    pub(crate) historical_manifest: PathBuf,
    pub(crate) baseline: Option<String>,
    pub(crate) bump: VersionBump,
    pub(crate) changes: Vec<RelevantChange>,
}

impl ReleaseUnitHistory {
    pub(crate) fn new(unit: ReleaseUnit) -> Self {
        Self {
            historical_root: unit.root.clone(),
            historical_manifest: unit.manifest.clone(),
            unit,
            baseline: None,
            bump: VersionBump::None,
            changes: Vec::new(),
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.baseline.is_none()
    }

    pub(crate) fn register_change(&mut self, change: RelevantChange) {
        self.bump = self.bump.max(change.bump);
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
