use std::error::Error;

use crate::transpilation::ConfiguredEnvironment;

pub(crate) struct TargetRuntimes {
    runtimes: Vec<ConfiguredEnvironment>,
}

impl TargetRuntimes {
    pub(crate) fn resolve(
        runtime: Option<ConfiguredEnvironment>,
        runtimes: Option<Vec<ConfiguredEnvironment>>,
    ) -> Result<Self, Box<dyn Error>> {
        let runtimes = match (runtime, runtimes) {
            (Some(_), Some(_)) => {
                return Err("runtime and runtimes cannot be specified together".into());
            }

            (Some(runtime), None) => vec![runtime],

            (None, Some(runtimes)) => runtimes,

            (None, None) => vec![ConfiguredEnvironment::Generic],
        };

        if runtimes.is_empty() {
            return Err("target runtimes cannot be empty".into());
        }

        for (index, runtime) in runtimes.iter().enumerate() {
            if runtimes[..index].contains(runtime) {
                return Err(format!("duplicate target runtime: {runtime:?}").into());
            }
        }

        Ok(Self { runtimes })
    }

    pub(crate) fn into_runtimes(self) -> Vec<ConfiguredEnvironment> {
        self.runtimes
    }
}
