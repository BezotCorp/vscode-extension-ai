use std::{error::Error, path::Path};

use crate::{cli_environment::Cli, storage::TestStorage, templates::TemplateIndex};

pub(crate) struct EntryPoint {
    cli: Cli,
}

impl EntryPoint {
    pub(crate) fn new() -> Self {
        Self { cli: Cli::new() }
    }

    pub(crate) fn execute(self) -> Result<(), Box<dyn Error>> {
        let arguments = self.cli.into_arguments();

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");

        let index = TemplateIndex::load(&root)?;
        let template = index.select(&arguments)?;

        let storage = TestStorage::create()?;

        template.materialize(&root, storage.path())?;

        println!("{}", storage.persist().display());

        Ok(())
    }
}
