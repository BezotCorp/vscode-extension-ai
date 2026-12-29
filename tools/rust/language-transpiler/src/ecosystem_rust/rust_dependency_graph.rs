use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

pub(crate) struct RustDependencyGraph {
    dependencies: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl RustDependencyGraph {
    pub(crate) fn new(
        dependencies: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    ) -> Result<Self, Box<dyn Error>> {
        for (source, required) in &dependencies {
            for dependency in required {
                if !dependencies.contains_key(dependency) {
                    return Err(format!(
                        "local Cargo dependency of {} has no transpiler configuration: {}",
                        source.display(),
                        dependency.display(),
                    )
                    .into());
                }
            }
        }

        Ok(Self { dependencies })
    }

    pub(crate) fn batches(&self) -> Result<Vec<Vec<PathBuf>>, Box<dyn Error>> {
        let mut pending = self.dependencies.clone();
        let mut batches = Vec::new();

        while !pending.is_empty() {
            let ready = pending
                .iter()
                .filter(|(_, dependencies)| dependencies.is_empty())
                .map(|(source, _)| source.clone())
                .collect::<Vec<_>>();

            if ready.is_empty() {
                let blocked = pending
                    .keys()
                    .map(|source| source.display().to_string())
                    .collect::<Vec<_>>();

                return Err(
                    format!("cyclic Cargo dependencies block: {}", blocked.join(", "),).into(),
                );
            }

            for source in &ready {
                pending.remove(source);
            }

            for dependencies in pending.values_mut() {
                for source in &ready {
                    dependencies.remove(source);
                }
            }

            batches.push(ready);
        }

        Ok(batches)
    }
}
