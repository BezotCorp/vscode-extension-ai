pub(crate) struct I32Ts;

impl I32Ts {
    pub(crate) const NAME: &'static str = "I32";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i32: unique symbol;

export type I32 = number & {
  readonly [__rust_i32]: "i32";
};

function constructI32(value: number): I32 {
  if (!Number.isInteger(value) || value < -2147483648 || value > 2147483647) {
    throw new RangeError("value is outside the Rust i32 range");
  }

  return (value === 0 ? 0 : value) as I32;
}
export const i32 = Object.assign(
  constructI32,
  rustIntegerOperations<I32>(
    (value) => constructI32(Number(value)),
    constructI32,
    32,
    true,
  ),
);

"#;
}
