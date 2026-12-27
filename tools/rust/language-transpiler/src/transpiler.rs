use std::error::Error;

use crate::transpilation::TranspilationEngine;

pub(crate) struct Transpiler {
    engines: Vec<Box<dyn TranspilationEngine>>,
}

impl Transpiler {
    pub(crate) fn new(engines: Vec<Box<dyn TranspilationEngine>>) -> Self {
        Self { engines }
    }

    pub(crate) fn generate(&self) -> Result<(), Box<dyn Error>> {
        self.run(|engine| engine.generate())
    }

    pub(crate) fn check(&self) -> Result<(), Box<dyn Error>> {
        self.run(|engine| engine.check())
    }

    fn run(
        &self,
        operation: impl Fn(&dyn TranspilationEngine) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let mut failures = Vec::new();

        for engine in &self.engines {
            if let Err(error) = operation(engine.as_ref()) {
                failures.push(error);
            }
        }

        match failures.len() {
            0 => Ok(()),
            1 => Err(failures.remove(0)),
            _ => Err(failures
                .into_iter()
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
                .join("\n")
                .into()),
        }
    }
}
