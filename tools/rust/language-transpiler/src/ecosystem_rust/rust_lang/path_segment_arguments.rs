use std::error::Error;

use syn::{GenericArgument, PathArguments, PathSegment, Type};

/*
 * PathSegment belongs to syn: an extension trait is how it
 * gets the behavior that reads its generic arguments.
 */
pub(crate) trait PathSegmentArguments {
    fn type_arguments(&self) -> Result<Vec<&Type>, Box<dyn Error>>;

    fn single_type_argument(&self) -> Result<&Type, Box<dyn Error>>;
}

impl PathSegmentArguments for PathSegment {
    fn type_arguments(&self) -> Result<Vec<&Type>, Box<dyn Error>> {
        match &self.arguments {
            PathArguments::None => Ok(Vec::new()),

            PathArguments::AngleBracketed(arguments) => {
                let mut types = Vec::new();

                for argument in &arguments.args {
                    match argument {
                        GenericArgument::Lifetime(_) => {}

                        GenericArgument::Type(value) => {
                            types.push(value);
                        }

                        GenericArgument::Const(_) => {
                            return Err(format!(
                                "const generic arguments on {} are not supported yet",
                                self.ident,
                            )
                            .into());
                        }

                        GenericArgument::AssocType(_)
                        | GenericArgument::AssocConst(_)
                        | GenericArgument::Constraint(_) => {
                            return Err(format!(
                                "associated generic arguments on {} are not supported yet",
                                self.ident,
                            )
                            .into());
                        }

                        _ => {
                            return Err(
                                format!("unknown generic argument on {}", self.ident,).into()
                            );
                        }
                    }
                }

                Ok(types)
            }

            PathArguments::Parenthesized(_) => Err(format!(
                "parenthesized generic arguments on {} are not supported",
                self.ident,
            )
            .into()),
        }
    }

    fn single_type_argument(&self) -> Result<&Type, Box<dyn Error>> {
        let arguments = self.type_arguments()?;

        if arguments.len() != 1 {
            return Err(format!("{} requires exactly one type argument", self.ident,).into());
        }

        Ok(arguments[0])
    }
}
