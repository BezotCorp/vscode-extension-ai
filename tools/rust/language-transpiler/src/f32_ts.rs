pub(crate) struct F32Ts;

impl F32Ts {
    pub(crate) const NAME: &'static str = "F32";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_f32: unique symbol;

export type F32 = number & {
  readonly [__rust_f32]: "f32";
};

export function f32(value: number): F32 {
  if (!Object.is(Math.fround(value), value)) {
    throw new RangeError("value is not exactly representable as Rust f32");
  }

  return value as F32;
}
"#;
}
