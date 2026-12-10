pub(crate) struct RemoteComparison {
    base_revision: String,
    target_revision: String,
    revisions: Vec<String>,
}

impl RemoteComparison {
    pub(crate) fn new(
        base_revision: String,
        target_revision: String,
        revisions: Vec<String>,
    ) -> Self {
        Self {
            base_revision,
            target_revision,
            revisions,
        }
    }

    pub(crate) fn into_parts(self) -> (String, String, Vec<String>) {
        (self.base_revision, self.target_revision, self.revisions)
    }
}
