pub(crate) struct I8Ts;

impl I8Ts {
    pub(crate) const NAME: &'static str = "I8";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i8: unique symbol;

export type I8 = number & {
  readonly [__rust_i8]: "i8";
};

export function i8(value: number): I8 {
  if (!Number.isInteger(value) || value < -128 || value > 127) {
    throw new RangeError("value is outside the Rust i8 range");
  }

  return value as I8;
}
"#;
}
