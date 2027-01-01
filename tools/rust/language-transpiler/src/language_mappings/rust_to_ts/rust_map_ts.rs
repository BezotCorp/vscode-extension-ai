pub(crate) struct RustMapTs;

impl RustMapTs {
    pub(crate) const RUNTIME: &'static str = r#"export function rustMapGet<K, V>(
  entries: ReadonlyMap<K, V>,
  key: K,
): V | null {
  return entries.get(key) ?? null;
}

export function rustMapRemove<K, V>(
  entries: Map<K, V>,
  key: K,
): V | null {
  const previous = entries.get(key) ?? null;

  entries.delete(key);

  return previous;
}

export function rustMapInsert<K, V>(
  entries: Map<K, V>,
  key: K,
  value: V,
): V | null {
  const previous = entries.get(key) ?? null;

  entries.set(key, value);

  return previous;
}
"#;
}
