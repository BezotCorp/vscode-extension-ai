pub(crate) struct I64Ts;

impl I64Ts {
    pub(crate) const NAME: &'static str = "I64";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i64: unique symbol;

export type I64 = bigint & {
  readonly [__rust_i64]: "i64";
};

function constructI64(value: bigint): I64 {
  if (typeof value !== "bigint") {
    throw new TypeError("Expected bigint for Rust i64");
  }

  if (value < -(1n << 63n) || value > (1n << 63n) - 1n) {
    throw new RangeError("value is outside the Rust i64 range");
  }

  return value as I64;
}
export const i64 = Object.assign(
  constructI64,
  rustIntegerOperations<I64>(
    (value) => constructI64(BigInt(value)),
    constructI64,
    64,
    true,
  ),
);

"#;
}
