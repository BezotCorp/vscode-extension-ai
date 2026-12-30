pub(crate) struct I128Ts;

impl I128Ts {
    pub(crate) const NAME: &'static str = "I128";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i128: unique symbol;

export type I128 = bigint & {
  readonly [__rust_i128]: "i128";
};

function constructI128(value: bigint): I128 {
  if (typeof value !== "bigint") {
    throw new TypeError("Expected bigint for Rust i128");
  }

  if (value < -(1n << 127n) || value > (1n << 127n) - 1n) {
    throw new RangeError("value is outside the Rust i128 range");
  }

  return value as I128;
}
export const i128 = Object.assign(
  constructI128,
  rustIntegerOperations<I128>(
    (value) => constructI128(BigInt(value)),
    constructI128,
    128,
    true,
  ),
);

"#;
}
