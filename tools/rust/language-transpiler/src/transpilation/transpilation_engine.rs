use std::error::Error;

pub(crate) trait TranspilationEngine {
    fn generate(&self) -> Result<(), Box<dyn Error>>;

    fn check(&self) -> Result<(), Box<dyn Error>>;
}
