pub(crate) struct U8Ts;

impl U8Ts {
    pub(crate) const NAME: &'static str = "U8";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_u8: unique symbol;

export type U8 = number & {
  readonly [__rust_u8]: "u8";
};

function constructU8(value: number): U8 {
  if (!Number.isInteger(value) || value < 0 || value > 255) {
    throw new RangeError("value is outside the Rust u8 range");
  }

  return (value === 0 ? 0 : value) as U8;
}
export const u8 = Object.assign(
  constructU8,
  rustIntegerOperations<U8>(
    (value) => constructU8(Number(value)),
    constructU8,
    8,
    false,
  ),
);

"#;
}
