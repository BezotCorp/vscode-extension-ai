pub(crate) struct U16Ts;

impl U16Ts {
    pub(crate) const NAME: &'static str = "U16";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_u16: unique symbol;

export type U16 = number & {
  readonly [__rust_u16]: "u16";
};

function constructU16(value: number): U16 {
  if (!Number.isInteger(value) || value < 0 || value > 65535) {
    throw new RangeError("value is outside the Rust u16 range");
  }

  return (value === 0 ? 0 : value) as U16;
}
export const u16 = Object.assign(
  constructU16,
  rustIntegerOperations<U16>(
    (value) => constructU16(Number(value)),
    constructU16,
    16,
    false,
  ),
);

"#;
}
