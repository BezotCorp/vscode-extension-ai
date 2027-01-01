pub(crate) struct RustVecTs;

impl RustVecTs {
    pub(crate) const RUNTIME: &'static str = r#"export function rustVecGet<T>(
  values: readonly T[],
  index: number | bigint,
): T | null {
  const position = Number(usize.fromInteger(index));

  if (
    !Number.isSafeInteger(position) ||
    position < 0 ||
    position >= values.length
  ) {
    return null;
  }

  if (!(position in values)) {
    throw new TypeError("Invalid sparse Rust vector");
  }

  return values[position];
}

export function rustVecTruncate<T>(
  values: T[],
  length: number | bigint,
): null {
  const limit = BigInt(usize.fromInteger(length));

  if (limit < BigInt(values.length)) {
    values.length = Number(limit);
  }

  return null;
}

export function rustPosition(
  values: readonly unknown[],
  index: number | bigint,
): number {
  const position = Number(usize.fromInteger(index));

  if (
    !Number.isSafeInteger(position) ||
    position < 0 ||
    position >= values.length
  ) {
    throw new RangeError("Rust index out of bounds");
  }

  return position;
}

export function rustIndex<T>(
  values: readonly T[],
  index: number | bigint,
): T {
  const position = rustPosition(values, index);

  if (!(position in values)) {
    throw new TypeError("Invalid sparse Rust vector");
  }

  return values[position];
}

export function rustToVec(
  value: Uint8Array,
): U8[];

export function rustToVec<T>(
  value: ArrayLike<T>,
): T[];

export function rustToVec(
  value: ArrayLike<unknown>,
): unknown[] {
  if (value instanceof Uint8Array) {
    return Array.from(value, (byte) => u8(byte));
  }

  return Array.from(value);
}

export function rustIter<T>(
  values: readonly T[],
): IterableIterator<T> {
  return values.values();
}
"#;
}
