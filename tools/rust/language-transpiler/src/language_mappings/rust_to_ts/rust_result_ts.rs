use crate::language_mappings::MappedType;

/* Rust Result<T, E>, declared by the Rust runtime support file. */
pub(crate) struct RustResultTs;

impl RustResultTs {
    pub(crate) const NAME: &'static str = "RustResult";

    pub(crate) fn of(ok: MappedType, error: MappedType) -> MappedType {
        MappedType::named(Self::NAME, vec![ok, error])
    }
}
