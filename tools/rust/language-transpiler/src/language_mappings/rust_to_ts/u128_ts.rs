pub(crate) struct U128Ts;

impl U128Ts {
    pub(crate) const NAME: &'static str = "U128";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_u128: unique symbol;

export type U128 = bigint & {
  readonly [__rust_u128]: "u128";
};

export function u128(value: bigint): U128 {
  if (value < 0n || value > (1n << 128n) - 1n) {
    throw new RangeError("value is outside the Rust u128 range");
  }

  return value as U128;
}
"#;
}
