/* What an operand of a Rust operator is, as far as JavaScript cares. */
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RustOperand {
    Integer(String),
    IntegerLiteral,
    Single,
    Double,
    Boolean,
    Text,
    UnitEnum { renamed: bool },
    None,
    Composite,
    Unknown,
}

impl RustOperand {
    /* Whether `===` means what Rust's `==` means for this operand. */
    pub(crate) fn has_value_identity(&self) -> bool {
        matches!(
            self,
            Self::Integer(_)
                | Self::IntegerLiteral
                | Self::Single
                | Self::Double
                | Self::Boolean
                | Self::Text
                | Self::UnitEnum { .. }
        )
    }

    pub(crate) fn is_composite(&self) -> bool {
        matches!(self, Self::Composite)
    }
}
