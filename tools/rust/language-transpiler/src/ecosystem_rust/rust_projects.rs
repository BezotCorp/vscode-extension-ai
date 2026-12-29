use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Path, PathBuf},
};

use crate::ecosystem_rust::{RustDependencyGraph, RustProject};

pub(crate) struct RustProjects {
    projects: BTreeMap<PathBuf, RustProject>,
    dependencies: BTreeSet<PathBuf>,
}

impl RustProjects {
    pub(crate) fn analyse<'a>(
        sources: impl IntoIterator<Item = &'a Path>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut projects = BTreeMap::new();
        let mut dependencies = BTreeSet::new();

        for source in sources {
            let source = source.canonicalize()?;

            if projects.contains_key(&source) {
                continue;
            }

            let project = RustProject::analyse(&source).map_err(|error| {
                format!("cannot analyse Rust project {}: {error}", source.display(),)
            })?;

            dependencies.extend(project.package().dependencies().iter().cloned());

            projects.insert(source, project);
        }

        Ok(Self {
            projects,
            dependencies,
        })
    }

    pub(crate) fn project(&self, source: &Path) -> Result<&RustProject, Box<dyn Error>> {
        self.projects.get(source).ok_or_else(|| {
            format!("Rust project has not been analysed: {}", source.display(),).into()
        })
    }

    pub(crate) fn dependency_graph(&self) -> Result<RustDependencyGraph, Box<dyn Error>> {
        let dependencies = self
            .projects
            .iter()
            .map(|(source, project)| {
                (
                    source.clone(),
                    project.package().dependencies().iter().cloned().collect(),
                )
            })
            .collect();

        RustDependencyGraph::new(dependencies)
    }

    pub(crate) fn is_dependency(&self, source: &Path) -> bool {
        self.dependencies.contains(source)
    }
}
