use std::fs;
use std::path::PathBuf;

use semver::Version;

use crate::Result;
use crate::manifest;
use crate::release_plan::ReleasePlan;
use crate::release_unit_history::ReleaseUnitHistory;
use crate::version_bump::VersionBump;

pub(crate) struct ReleasePreparer {
    plan: ReleasePlan,
    workspace_root: PathBuf,
}

impl ReleasePreparer {
    pub(crate) fn new(plan: ReleasePlan, workspace_root: PathBuf) -> Self {
        Self {
            plan,
            workspace_root,
        }
    }

    pub(crate) fn prepare(&self) -> Result<()> {
        let mut prepared = 0usize;

        for history in self.plan.histories() {
            if history.bump() == VersionBump::None {
                continue;
            }

            self.prepare_unit(history)?;
            prepared += 1;
        }

        println!("Prepared {prepared} release unit(s)",);

        Ok(())
    }

    fn prepare_unit(&self, history: &ReleaseUnitHistory) -> Result<()> {
        let next = history
            .bump()
            .next_version(history.unit().current_version());

        let manifest_path = self.workspace_root.join(history.unit().manifest());

        manifest::update_version(
            &manifest_path,
            history.unit().kind(),
            history.unit().current_version(),
            &next,
        )?;

        self.update_changelog(history, &next)?;

        println!(
            "{}: {} -> {}",
            history.unit().name(),
            history.unit().current_version(),
            next,
        );

        Ok(())
    }

    fn update_changelog(&self, history: &ReleaseUnitHistory, version: &Version) -> Result<()> {
        let path = self
            .workspace_root
            .join(history.unit().root())
            .join("CHANGELOG.md");

        let entry = changelog_entry(history, version);

        if path.is_file() {
            let existing = fs::read_to_string(&path)?;

            fs::write(path, prepend_entry(&existing, &entry))?;
        } else {
            let mut content = String::from("# Changelog\n\n");

            content.push_str(&entry);

            fs::write(path, content)?;
        }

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
