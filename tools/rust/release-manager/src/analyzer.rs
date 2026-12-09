use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::commit::Commit;
use crate::discovery::ReleaseUnitDiscovery;
use crate::file_change::FileChange;
use crate::git_repository::GitRepository;
use crate::manifest;
use crate::release_plan::ReleasePlan;
use crate::release_unit_history::ReleaseUnitHistory;
use crate::relevant_change::RelevantChange;
use crate::version_bump::VersionBump;
use crate::{Result, invalid};

pub(crate) struct ReleaseAnalyzer {
    repository: GitRepository,
    histories: Vec<ReleaseUnitHistory>,
}

impl ReleaseAnalyzer {
    pub(crate) fn new(repository: GitRepository) -> Result<Self> {
        let units = ReleaseUnitDiscovery::new(&repository).discover()?;

        if units.is_empty() {
            return Err(invalid("No versioned release units found").into());
        }

        Ok(Self {
            repository,
            histories: units.into_iter().map(ReleaseUnitHistory::new).collect(),
        })
    }

    pub(crate) fn analyze(mut self) -> Result<ReleasePlan> {
        for revision in self.repository.history_revisions()? {
            if self.all_closed() {
                break;
            }

            let commit = self.repository.commit(&revision)?;

            // Le merge n'est pas un changement métier supplémentaire.
            // Les commits qu'il a intégrés sont eux-mêmes présents dans
            // l'historique retourné par rev-list.
            if commit.is_merge() {
                continue;
            }

            self.process_commit(&commit)?;
        }

        let unresolved: Vec<_> = self
            .histories
            .iter()
            .filter(|history| history.is_open())
            .map(|history| history.unit().name())
            .collect();

        if !unresolved.is_empty() {
            return Err(invalid(format!(
                "Cannot find baseline or birth for: {}",
                unresolved.join(", "),
            ))
            .into());
        }

        for history in &mut self.histories {
            history.finish();
        }

        self.histories
            .sort_by(|left, right| left.unit().root().cmp(right.unit().root()));

        Ok(ReleasePlan::new(self.histories))
    }

    pub(crate) fn analyze_comparison(mut self) -> Result<ReleasePlan> {
        let base_revision = self
            .repository
            .base_revision()
            .ok_or_else(|| invalid("Comparison base is not configured"))?
            .to_owned();

        let mut reached_base = false;

        for revision in self.repository.history_revisions()? {
            if revision == base_revision {
                reached_base = true;
                break;
            }

            let commit = self.repository.commit(&revision)?;

            if commit.is_merge() {
                continue;
            }

            self.process_comparison_commit(&commit);
        }

        if !reached_base {
            return Err(invalid(format!(
                "Base {base_revision} was not reached while traversing target history",
            ))
            .into());
        }

        for history in &mut self.histories {
            if history.is_open() {
                history.close_at(base_revision.clone());
            }

            history.finish();
        }

        self.histories
            .sort_by(|left, right| left.unit().root().cmp(right.unit().root()));

        Ok(ReleasePlan::new(self.histories))
    }

    fn all_closed(&self) -> bool {
        self.histories.iter().all(|history| !history.is_open())
    }

    fn process_commit(&mut self, commit: &Commit) -> Result<()> {
        let affected = affected_units(commit, &self.histories);

        let bump = VersionBump::from_commit(commit.subject(), commit.body());

        for index in affected {
            if !self.histories[index].is_open() {
                continue;
            }

            if self.is_baseline(commit, &self.histories[index])? {
                self.histories[index].close_at(commit.sha().to_owned());

                continue;
            }

            self.histories[index].register_change(RelevantChange::new(
                commit.sha().to_owned(),
                commit.subject().to_owned(),
                bump,
            ));
        }

        self.follow_manifest_renames(commit);

        Ok(())
    }

    fn process_comparison_commit(&mut self, commit: &Commit) {
        let affected = affected_units(commit, &self.histories);

        let bump = VersionBump::from_commit(commit.subject(), commit.body());

        for index in affected {
            self.histories[index].register_change(RelevantChange::new(
                commit.sha().to_owned(),
                commit.subject().to_owned(),
                bump,
            ));
        }

        self.follow_manifest_renames(commit);
    }

    fn is_baseline(&self, commit: &Commit, history: &ReleaseUnitHistory) -> Result<bool> {
        if !manifest_touched(commit, history.historical_manifest()) {
            return Ok(false);
        }

        let Some(parent) = commit.parent() else {
            return Ok(true);
        };

        let parent_manifest = rename_source(commit, history.historical_manifest())
            .unwrap_or_else(|| history.historical_manifest().to_path_buf());

        let Some(parent_content) = self.repository.show_file_at(parent, &parent_manifest)? else {
            // Le manifeste n'existait pas avant ce commit :
            // naissance réelle de l'unité.
            return Ok(true);
        };

        let Some(parent_version) = manifest::version(history.unit().kind(), &parent_content)?
        else {
            // Le fichier existait, mais pas encore comme
            // package/crate versionné.
            return Ok(true);
        };

        // Si le parent avait une autre version, ce commit a
        // introduit la version actuellement présente à HEAD.
        Ok(parent_version != *history.unit().current_version())
    }

    fn follow_manifest_renames(&mut self, commit: &Commit) {
        for history in self
            .histories
            .iter_mut()
            .filter(|history| history.is_open())
        {
            let Some(old_manifest) = rename_source(commit, history.historical_manifest()) else {
                continue;
            };

            history.move_to_parent_manifest(old_manifest);
        }
    }
}

fn affected_units(commit: &Commit, histories: &[ReleaseUnitHistory]) -> BTreeSet<usize> {
    let mut affected = BTreeSet::new();

    for change in commit.changes() {
        match change {
            FileChange::Changed(path) => {
                if let Some(index) = unit_for_path(path, histories) {
                    affected.insert(index);
                }
            }

            FileChange::Renamed { old, new } => {
                if let Some(index) = unit_for_path(new, histories) {
                    affected.insert(index);
                }

                if let Some(index) = unit_for_path(old, histories) {
                    affected.insert(index);
                }
            }
        }
    }

    affected
}

fn unit_for_path(path: &Path, histories: &[ReleaseUnitHistory]) -> Option<usize> {
    histories
        .iter()
        .enumerate()
        .filter(|(_, history)| history.is_open())
        .filter(|(_, history)| {
            history.historical_root().as_os_str().is_empty()
                || path.starts_with(history.historical_root())
        })
        .max_by_key(|(_, history)| history.historical_root().components().count())
        .map(|(index, _)| index)
}

fn manifest_touched(commit: &Commit, manifest: &Path) -> bool {
    commit.changes().iter().any(|change| match change {
        FileChange::Changed(path) => path == manifest,

        FileChange::Renamed { new, .. } => new == manifest,
    })
}

fn rename_source(commit: &Commit, manifest: &Path) -> Option<PathBuf> {
    commit.changes().iter().find_map(|change| match change {
        FileChange::Renamed { old, new } if new == manifest => Some(old.clone()),

        _ => None,
    })
}
