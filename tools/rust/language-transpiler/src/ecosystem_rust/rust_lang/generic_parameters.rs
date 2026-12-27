use std::{collections::BTreeSet, error::Error};

use syn::{GenericParam, Generics};

pub(crate) trait GenericParameters {
    fn parameter_names(&self) -> Result<BTreeSet<String>, Box<dyn Error>>;
}

impl GenericParameters for Generics {
    fn parameter_names(&self) -> Result<BTreeSet<String>, Box<dyn Error>> {
        let mut result = BTreeSet::new();

        for parameter in &self.params {
            match parameter {
                GenericParam::Lifetime(_) => {}

                GenericParam::Type(parameter) => {
                    result.insert(parameter.ident.to_string());
                }

                GenericParam::Const(parameter) => {
                    return Err(format!(
                        "const generic parameter {} is not supported yet",
                        parameter.ident,
                    )
                    .into());
                }
            }
        }

        Ok(result)
    }
}
