pub(crate) struct BinaryData;

impl BinaryData {
    pub(crate) const CONTENT: &'static str = r#"export type Bytes = Uint8Array;
export type Utf8Bytes = string;

export function bytesFrom(
  value: Uint8Array | ArrayLike<number>,
): Bytes {
  return Uint8Array.from(value);
}

export function utf8BytesFrom(
  value: string | Uint8Array,
): Utf8Bytes {
  return typeof value === "string"
    ? value
    : new TextDecoder().decode(value);
}

"#;
}
