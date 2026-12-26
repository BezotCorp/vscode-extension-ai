use crate::release_unit_history::ReleaseUnitHistory;

#[derive(Debug)]
pub(crate) struct ReleasePlan {
    histories: Vec<ReleaseUnitHistory>,
}

impl ReleasePlan {
    pub(crate) fn new(histories: Vec<ReleaseUnitHistory>) -> Self {
        Self { histories }
    }

    pub(crate) fn histories(&self) -> &[ReleaseUnitHistory] {
        &self.histories
    }

    pub(crate) fn print(&self) {
        for history in &self.histories {
            let next_version = history
                .bump()
                .next_version(history.unit().current_version());

            println!(
                "{} [{}]",
                history.unit().name(),
                history.unit().kind().label(),
            );

            println!("  path: {}", history.unit().root().display(),);

            println!("  current: {}", history.unit().current_version(),);

            println!("  bump: {}", history.bump().label(),);

            println!("  next: {next_version}");

            if let Some(baseline) = history.baseline() {
                println!("  baseline: {}", short_commit(baseline),);
            }

            println!("  changes: {}", history.changes().len(),);

            for change in history.changes() {
                println!(
                    "    {} {} {}",
                    change.bump().label(),
                    short_commit(change.commit()),
                    change.subject(),
                );
            }

            println!();
        }
    }
}

fn short_commit(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}
