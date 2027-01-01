use std::path::PathBuf;

use semver::Version;

use crate::local_git_repository::LocalGitRepository;
use crate::manifest;
use crate::prepared_file::PreparedFile;
use crate::release_plan::ReleasePlan;
use crate::release_unit_history::ReleaseUnitHistory;
use crate::version_bump::VersionBump;
use crate::{Result, invalid};

pub(crate) struct ReleasePreparer {
    plan: ReleasePlan,
    workspace_root: PathBuf,
    revision: String,
}

impl ReleasePreparer {
    pub(crate) fn new(plan: ReleasePlan, workspace_root: PathBuf, revision: String) -> Self {
        Self {
            plan,
            workspace_root,
            revision,
        }
    }

    pub(crate) fn prepare(&self) -> Result<()> {
        let repository = LocalGitRepository::open(&self.workspace_root)?;

        if repository.resolve_revision("HEAD")? != self.revision {
            return Err(invalid("The analyzed revision is no longer checked out").into());
        }

        let mut files = Vec::new();
        let mut prepared = 0usize;

        for history in self.plan.histories() {
            if history.bump() == VersionBump::None {
                continue;
            }

            let next = history
                .bump()
                .next_version(history.unit().current_version());
            let manifest_path = history.unit().manifest();
            let original = repository
                .show_file_at(&self.revision, manifest_path)?
                .ok_or_else(|| invalid("The analyzed manifest is missing"))?;
            let updated = manifest::updated_version(
                &original,
                history.unit().kind(),
                history.unit().current_version(),
                &next,
            )?;

            files.push(PreparedFile::new(
                &self.workspace_root,
                manifest_path,
                Some(original),
                updated,
            )?);

            let changelog = history.unit().root().join("CHANGELOG.md");
            let previous = repository.show_file_at(&self.revision, &changelog)?;
            let entry = changelog_entry(history, &next);
            let updated = match previous.as_deref() {
                Some(content) => prepend_entry(content, &entry),
                None => format!("# Changelog\n\n{entry}"),
            };

            files.push(PreparedFile::new(
                &self.workspace_root,
                &changelog,
                previous,
                updated,
            )?);
            prepared += 1;
        }

        if repository.resolve_revision("HEAD")? != self.revision {
            return Err(invalid("The checked-out revision changed during preparation").into());
        }

        PreparedFile::apply_all(&files)?;
        println!("Prepared {prepared} release unit(s)");

        Ok(())
    }
}

fn changelog_entry(history: &ReleaseUnitHistory, version: &Version) -> String {
    let mut output = format!("## {version}\n\n");

    for bump in [
        VersionBump::Major,
        VersionBump::Minor,
        VersionBump::Patch,
        VersionBump::None,
    ] {
        let changes: Vec<_> = history
            .changes()
            .iter()
            .filter(|change| change.bump() == bump)
            .collect();

        if changes.is_empty() {
            continue;
        }

        output.push_str("### ");
        output.push_str(bump.changelog_heading());
        output.push_str("\n\n");

        for change in changes {
            output.push_str("- ");
            output.push_str(change.subject());
            output.push_str(" (");
            output.push_str(short_commit(change.commit()));
            output.push_str(")\n");
        }

        output.push('\n');
    }

    output
}

fn prepend_entry(existing: &str, entry: &str) -> String {
    if existing.starts_with("# Changelog") {
        let heading_end = existing
            .find('\n')
            .map(|position| position + 1)
            .unwrap_or(existing.len());

        let mut result = String::with_capacity(existing.len() + entry.len() + 2);

        result.push_str(&existing[..heading_end]);

        result.push('\n');
        result.push_str(entry);
        result.push_str(&existing[heading_end..]);

        return result;
    }

    let mut result = String::with_capacity(existing.len() + entry.len());

    result.push_str(entry);
    result.push_str(existing);

    result
}

fn short_commit(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}
