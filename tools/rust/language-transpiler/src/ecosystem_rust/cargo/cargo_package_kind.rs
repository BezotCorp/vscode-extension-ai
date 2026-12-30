#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CargoPackageKind {
    Library,
    Binary,
    LibraryAndBinary,
}

impl CargoPackageKind {
    pub(crate) fn from_targets(has_library: bool, has_binary: bool) -> Option<Self> {
        match (has_library, has_binary) {
            (true, false) => Some(Self::Library),
            (false, true) => Some(Self::Binary),
            (true, true) => Some(Self::LibraryAndBinary),
            (false, false) => None,
        }
    }

    pub(crate) fn has_library(self) -> bool {
        matches!(self, Self::Library | Self::LibraryAndBinary)
    }

    pub(crate) fn has_binary(self) -> bool {
        matches!(self, Self::Binary | Self::LibraryAndBinary)
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Library => "library",
            Self::Binary => "binary",
            Self::LibraryAndBinary => "library_and_binary",
        }
    }
}
