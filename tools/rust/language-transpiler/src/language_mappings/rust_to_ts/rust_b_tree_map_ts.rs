pub(crate) struct RustBTreeMapTs;

impl RustBTreeMapTs {
    pub(crate) const RUNTIME: &'static str = r#"export function rustBTreeEntries<V>(
  entries: ReadonlyMap<string, V>,
): Array<[string, V]> {
  const encoder = new TextEncoder();

  return Array.from(entries.entries()).sort(([left], [right]) => {
    const a = encoder.encode(left);
    const b = encoder.encode(right);

    for (let index = 0; index < Math.min(a.length, b.length); index++) {
      if (a[index] !== b[index]) {
        return a[index] - b[index];
      }
    }

    return a.length - b.length;
  });
}
"#;
}
