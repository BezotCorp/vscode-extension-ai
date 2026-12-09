pub(crate) struct I32Ts;

impl I32Ts {
    pub(crate) const NAME: &'static str = "I32";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_i32: unique symbol;

export type I32 = number & {
  readonly [__rust_i32]: "i32";
};

export function i32(value: number): I32 {
  if (!Number.isInteger(value) || value < -2147483648 || value > 2147483647) {
    throw new RangeError("value is outside the Rust i32 range");
  }

  return value as I32;
}
"#;
}
