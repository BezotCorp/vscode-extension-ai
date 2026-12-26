pub(crate) struct U16Ts;

impl U16Ts {
    pub(crate) const NAME: &'static str = "U16";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_u16: unique symbol;

export type U16 = number & {
  readonly [__rust_u16]: "u16";
};

export function u16(value: number): U16 {
  if (!Number.isInteger(value) || value < 0 || value > 65535) {
    throw new RangeError("value is outside the Rust u16 range");
  }

  return value as U16;
}
"#;
}
