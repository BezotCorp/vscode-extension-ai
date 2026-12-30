pub(crate) struct CharTs;

impl CharTs {
    pub(crate) const NAME: &'static str = "RustChar";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_char: unique symbol;

export type RustChar = string & {
  readonly [__rust_char]: "char";
};

export function rustChar(value: string): RustChar {
  const characters = Array.from(value);

  if (characters.length !== 1) {
    throw new RangeError("value is not exactly one Rust char");
  }

  const codePoint = value.codePointAt(0);

  if (
    codePoint === undefined ||
    (codePoint >= 0xd800 && codePoint <= 0xdfff)
  ) {
    throw new RangeError("value is not a valid Rust Unicode scalar value");
  }

  return value as RustChar;
}
"#;
}
