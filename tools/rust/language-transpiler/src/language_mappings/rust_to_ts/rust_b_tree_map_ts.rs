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

/* Sorts a map or set in place, keeping the order of a Rust BTree collection. */
export function rustBTreeOrder<C extends Map<any, any> | Set<any>>(
  collection: C,
): C {
  const entries = Array.from(collection.entries()) as Array<[any, any]>;

  entries.sort(([left], [right]) => {
    if (typeof left === "string") {
      return rustCompareStrings(left, right);
    }

    return left < right ? -1 : left > right ? 1 : 0;
  });

  collection.clear();

  for (const [key, value] of entries) {
    if (collection instanceof Map) {
      collection.set(key, value);
    } else {
      collection.add(key);
    }
  }

  return collection;
}

export function rustBTreeMapInsert<K, V>(
  entries: Map<K, V>,
  key: K,
  value: V,
): V | null {
  const added = !entries.has(key);
  const previous = rustMapInsert(entries, key, value);

  if (added) {
    rustBTreeOrder(entries);
  }

  return previous;
}
"#;
}
