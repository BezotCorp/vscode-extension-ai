pub(crate) struct U128Ts;

impl U128Ts {
    pub(crate) const NAME: &'static str = "U128";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_u128: unique symbol;

export type U128 = bigint & {
  readonly [__rust_u128]: "u128";
};

function constructU128(value: bigint): U128 {
  if (typeof value !== "bigint") {
    throw new TypeError("Expected bigint for Rust u128");
  }

  if (value < 0n || value > (1n << 128n) - 1n) {
    throw new RangeError("value is outside the Rust u128 range");
  }

  return value as U128;
}
export const u128 = Object.assign(
  constructU128,
  rustIntegerOperations<U128>(
    (value) => constructU128(BigInt(value)),
    constructU128,
    128,
    false,
  ),
);

"#;
}
