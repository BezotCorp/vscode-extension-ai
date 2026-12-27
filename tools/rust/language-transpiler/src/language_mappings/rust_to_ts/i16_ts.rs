pub(crate) struct I16Ts;

impl I16Ts {
    pub(crate) const NAME: &'static str = "I16";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i16: unique symbol;

export type I16 = number & {
  readonly [__rust_i16]: "i16";
};

function constructI16(value: number): I16 {
  if (!Number.isInteger(value) || value < -32768 || value > 32767) {
    throw new RangeError("value is outside the Rust i16 range");
  }

  return (value === 0 ? 0 : value) as I16;
}
export const i16 = Object.assign(
  constructI16,
  rustIntegerOperations<I16>(
    (value) => constructI16(Number(value)),
    constructI16,
    16,
    true,
  ),
);

"#;
}
