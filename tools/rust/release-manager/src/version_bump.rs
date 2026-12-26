use semver::Version;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum VersionBump {
    None,
    Patch,
    Minor,
    Major,
}

impl VersionBump {
    pub(crate) fn from_commit(subject: &str, body: &str) -> Self {
        if Self::is_breaking(subject, body) {
            return Self::Major;
        }

        match Self::commit_type(subject) {
            "feat" => Self::Minor,
            "fix" => Self::Patch,
            "chore" => Self::None,
            _ => Self::None,
        }
    }

    pub(crate) fn next_version(self, current: &Version) -> Version {
        match self {
            Self::None => current.clone(),
            Self::Patch => Version::new(current.major, current.minor, current.patch + 1),
            Self::Minor => Version::new(current.major, current.minor + 1, 0),
            Self::Major => Version::new(current.major + 1, 0, 0),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        }
    }

    pub(crate) fn changelog_heading(self) -> &'static str {
        match self {
            Self::Major => "Breaking Changes",
            Self::Minor => "Features",
            Self::Patch => "Fixes",
            Self::None => "Other Changes",
        }
    }

    fn commit_type(subject: &str) -> &str {
        let prefix = subject
            .split_once(':')
            .map(|(prefix, _)| prefix)
            .unwrap_or(subject);

        prefix
            .split_once('(')
            .map(|(commit_type, _)| commit_type)
            .unwrap_or(prefix)
            .trim_end_matches('!')
            .trim()
    }

    fn is_breaking(subject: &str, body: &str) -> bool {
        let prefix = subject
            .split_once(':')
            .map(|(prefix, _)| prefix)
            .unwrap_or(subject);

        if prefix.trim().ends_with('!') {
            return true;
        }

        body.lines().any(|line| {
            let line = line.trim_start();

            line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:")
        })
    }
}
