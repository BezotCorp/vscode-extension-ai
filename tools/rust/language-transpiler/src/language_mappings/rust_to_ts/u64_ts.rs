pub(crate) struct U64Ts;

impl U64Ts {
    pub(crate) const NAME: &'static str = "U64";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_u64: unique symbol;

export type U64 = bigint & {
  readonly [__rust_u64]: "u64";
};

export function u64(value: bigint): U64 {
  if (value < 0n || value > (1n << 64n) - 1n) {
    throw new RangeError("value is outside the Rust u64 range");
  }

  return value as U64;
}
"#;
}
