pub(crate) struct I64Ts;

impl I64Ts {
    pub(crate) const NAME: &'static str = "I64";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i64: unique symbol;

export type I64 = bigint & {
  readonly [__rust_i64]: "i64";
};

export function i64(value: bigint): I64 {
  if (value < -(1n << 63n) || value > (1n << 63n) - 1n) {
    throw new RangeError("value is outside the Rust i64 range");
  }

  return value as I64;
}
"#;
}
