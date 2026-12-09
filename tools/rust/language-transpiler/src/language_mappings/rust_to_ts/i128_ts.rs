pub(crate) struct I128Ts;

impl I128Ts {
    pub(crate) const NAME: &'static str = "I128";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i128: unique symbol;

export type I128 = bigint & {
  readonly [__rust_i128]: "i128";
};

export function i128(value: bigint): I128 {
  if (value < -(1n << 127n) || value > (1n << 127n) - 1n) {
    throw new RangeError("value is outside the Rust i128 range");
  }

  return value as I128;
}
"#;
}
