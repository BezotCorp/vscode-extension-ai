use std::{error::Error, path::Path};

use serde_json::{Value, json};

use crate::{
    ecosystem_rust::CargoPackage, generated_path::GeneratedPath, transpilation::CargoPackageJson,
};

#[derive(Default)]
pub(crate) struct PublicationPlan {
    batches: Vec<Vec<Value>>,
}

impl PublicationPlan {
    pub(crate) fn add_package(
        &mut self,
        batch: usize,
        package: &CargoPackage,
        output: &Path,
    ) -> Result<(), Box<dyn Error>> {
        if CargoPackageJson::is_private(package) {
            return Ok(());
        }

        let path = output.normalized()?;

        self.batches.resize_with(batch + 1, Vec::new);

        self.batches[batch].push(json!({
            "name": CargoPackageJson::package_name(package),
            "version": package.version(),
            "path": path.manifest_entry(),
        }));

        Ok(())
    }

    pub(crate) fn render(&self) -> Result<String, Box<dyn Error>> {
        let batches = self
            .batches
            .iter()
            .filter(|batch| !batch.is_empty())
            .collect::<Vec<_>>();

        Ok(serde_json::to_string_pretty(&json!({
            "publication": {
                "typescript": batches,
            }
        }))?)
    }
}
