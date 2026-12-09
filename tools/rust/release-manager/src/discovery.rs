use std::path::Path;

use crate::Result;
use crate::git_repository::GitRepository;
use crate::manifest;
use crate::release_unit::ReleaseUnit;
use crate::release_unit_kind::ReleaseUnitKind;

pub(crate) struct ReleaseUnitDiscovery<'a> {
    repository: &'a GitRepository,
}

impl<'a> ReleaseUnitDiscovery<'a> {
    pub(crate) fn new(repository: &'a GitRepository) -> Self {
        Self { repository }
    }

    pub(crate) fn discover(&self) -> Result<Vec<ReleaseUnit>> {
        let mut units = Vec::new();

        for path in self.repository.head_files()? {
            let Some(kind) = manifest_kind(&path) else {
                continue;
            };

            let Some(content) = self
                .repository
                .show_file_at(self.repository.revision(), &path)?
            else {
                continue;
            };

            let Some((name, current_version)) = manifest::identity(kind, &content)? else {
                continue;
            };

            let root = path.parent().unwrap_or_else(|| Path::new("")).to_path_buf();

            units.push(ReleaseUnit {
                name,
                root,
                manifest: path,
                kind,
                current_version,
            });
        }

        units.sort_by(|left, right| left.root.cmp(&right.root));

        Ok(units)
    }
}

fn manifest_kind(path: &Path) -> Option<ReleaseUnitKind> {
    match path.file_name()?.to_str()? {
        "Cargo.toml" => Some(ReleaseUnitKind::Cargo),
        "package.json" => Some(ReleaseUnitKind::Npm),
        _ => None,
    }
}
