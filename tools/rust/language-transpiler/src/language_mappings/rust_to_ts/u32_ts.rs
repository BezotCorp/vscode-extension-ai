pub(crate) struct U32Ts;

impl U32Ts {
    pub(crate) const NAME: &'static str = "U32";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_u32: unique symbol;

export type U32 = number & {
  readonly [__rust_u32]: "u32";
};

function constructU32(value: number): U32 {
  if (!Number.isInteger(value) || value < 0 || value > 4294967295) {
    throw new RangeError("value is outside the Rust u32 range");
  }

  return (value === 0 ? 0 : value) as U32;
}
export const u32 = Object.assign(
  constructU32,
  rustIntegerOperations<U32>(
    (value) => constructU32(Number(value)),
    constructU32,
    32,
    false,
  ),
);

"#;
}
