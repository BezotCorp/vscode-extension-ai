use crate::ecosystem_rust::RustInteger;

/* The bounds of a Rust integer, written as TypeScript bigint expressions. */
pub(crate) struct TypeScriptIntegerBounds {
    minimum: String,
    maximum: String,
}

impl TypeScriptIntegerBounds {
    pub(crate) fn of(integer: RustInteger) -> Self {
        let width = integer.width();

        if integer.is_signed() {
            let shift = width - 1;

            Self {
                minimum: format!("-(1n << {shift}n)"),
                maximum: format!("((1n << {shift}n) - 1n)"),
            }
        } else {
            Self {
                minimum: "0n".to_owned(),
                maximum: format!("((1n << {width}n) - 1n)"),
            }
        }
    }

    pub(crate) fn minimum(&self) -> &str {
        &self.minimum
    }

    pub(crate) fn maximum(&self) -> &str {
        &self.maximum
    }
}
