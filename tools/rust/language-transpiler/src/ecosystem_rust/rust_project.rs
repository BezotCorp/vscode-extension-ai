use std::{error::Error, path::Path};

use crate::ecosystem_rust::{CargoPackage, CrateParser, RustDeclaration, RustProgram, RustSyntax};

pub(crate) struct RustProject {
    package: CargoPackage,
    declarations: Vec<RustDeclaration>,
    program: RustProgram,
}

impl RustProject {
    pub(crate) fn analyse(source: &Path) -> Result<Self, Box<dyn Error>> {
        let package = CargoPackage::inspect(source)?;
        let syntax = RustSyntax::parse(source)?;

        let declarations = CrateParser::new(package.kind().has_binary()).parse(&syntax)?;

        let program = RustProgram::from_syntax(syntax);

        Ok(Self {
            package,
            declarations,
            program,
        })
    }

    pub(crate) fn package(&self) -> &CargoPackage {
        &self.package
    }

    pub(crate) fn declarations(&self) -> &[RustDeclaration] {
        &self.declarations
    }

    pub(crate) fn program(&self) -> &RustProgram {
        &self.program
    }
}
