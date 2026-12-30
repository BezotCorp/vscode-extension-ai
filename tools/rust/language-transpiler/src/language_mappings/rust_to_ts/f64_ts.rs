pub(crate) struct F64Ts;

impl F64Ts {
    pub(crate) fn cast_integer(value: &str) -> String {
        format!("Number({value})")
    }

    pub(crate) fn cast_float(value: &str) -> String {
        value.to_owned()
    }
}
