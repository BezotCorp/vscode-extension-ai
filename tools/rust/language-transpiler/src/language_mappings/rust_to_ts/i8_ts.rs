pub(crate) struct I8Ts;

impl I8Ts {
    pub(crate) const NAME: &'static str = "I8";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i8: unique symbol;

export type I8 = number & {
  readonly [__rust_i8]: "i8";
};

function constructI8(value: number): I8 {
  if (!Number.isInteger(value) || value < -128 || value > 127) {
    throw new RangeError("value is outside the Rust i8 range");
  }

  return (value === 0 ? 0 : value) as I8;
}
export const i8 = Object.assign(
  constructI8,
  rustIntegerOperations<I8>(
    (value) => constructI8(Number(value)),
    constructI8,
    8,
    true,
  ),
);

"#;
}
