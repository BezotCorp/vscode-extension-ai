#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReleaseUnitKind {
    Cargo,
    Npm,
}

impl ReleaseUnitKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Cargo => "cargo",
            Self::Npm => "npm",
        }
    }
}
