pub(crate) struct RustStringTs;

impl RustStringTs {
    pub(crate) const RUNTIME: &'static str = r#"export function rustSplitOnce(
  value: string,
  separator: string,
): [string, string] | null {
  const index = value.indexOf(separator);

  if (index < 0) {
    return null;
  }

  return [
    value.slice(0, index),
    value.slice(index + separator.length),
  ];
}
"#;
}
