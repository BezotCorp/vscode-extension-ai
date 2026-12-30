use crate::version_bump::VersionBump;

#[derive(Debug)]
pub(crate) struct RelevantChange {
    commit: String,
    subject: String,
    bump: VersionBump,
}

impl RelevantChange {
    pub(crate) fn new(commit: String, subject: String, bump: VersionBump) -> Self {
        Self {
            commit,
            subject,
            bump,
        }
    }

    pub(crate) fn commit(&self) -> &str {
        &self.commit
    }

    pub(crate) fn subject(&self) -> &str {
        &self.subject
    }

    pub(crate) fn bump(&self) -> VersionBump {
        self.bump
    }
}
