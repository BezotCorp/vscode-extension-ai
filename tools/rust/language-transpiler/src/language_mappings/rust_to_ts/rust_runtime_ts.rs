/* The support file that gives generated code its Rust semantics. */
pub(crate) struct RustRuntimeTs;

impl RustRuntimeTs {
    pub(crate) const MODULE: &'static str = "./rust_runtime";
    pub(crate) const PATH: &'static str = "src/rust_runtime.ts";

    pub(crate) const HELPERS: &'static [&'static str] = &[
        "RustOptionBoundary",
        "RustResultBoundary",
        "rustCheckedInteger",
        "rustMapGet",
        "rustMapInsert",
        "rustBTreeEntries",
        "rustSkip",
        "rustSplitOnce",
        "rustParseInteger",
        "rustAndThen",
        "rustIndex",
        "rustCollect",
        "rustFilter",
        "rustFind",
        "rustIter",
        "rustLen",
        "rustMap",
        "rustMapErr",
        "rustOkOr",
        "rustOptionMap",
        "rustOptionUnwrap",
        "rustOptionUnwrapOr",
        "rustToVec",
        "rustTry",
        "rustUnwrap",
        "rustUnwrapOr",
    ];

    pub(crate) const CONTENT: &'static str = r#"import type { U8, Usize } from "./rust_types";

export type RustResult<T, E> =
  | { Ok: T }
  | { Err: E };

export class RustResultFailure<E> extends Error {
  public constructor(
    public readonly error: E,
  ) {
    super("Rust Result propagated with ?");
  }
}

export function rustTry<T, E>(
  value: RustResult<T, E>,
): T {
  if ("Err" in value) {
    throw new RustResultFailure(value.Err);
  }

  return value.Ok;
}

export class RustResultBoundary<E> {
  private readonly signal = new Error("Rust Result propagation");

  private failure: { Err: E } | null = null;

  public take<T>(value: RustResult<T, E>): T {
    if ("Err" in value) {
      this.failure = { Err: value.Err };

      throw this.signal;
    }

    return value.Ok;
  }

  public recover(error: unknown): { Err: E } {
    if (error === this.signal && this.failure !== null) {
      return this.failure;
    }

    throw error;
  }
}

export class RustOptionBoundary {
  private readonly signal = new Error("Rust Option propagation");

  public take<T>(value: T | null): T {
    if (value === null) {
      throw this.signal;
    }

    return value;
  }

  public recover(error: unknown): null {
    if (error === this.signal) {
      return null;
    }

    throw error;
  }
}

export function rustIter<T>(
  values: readonly T[],
): IterableIterator<T> {
  return values.values();
}

export function rustFind<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): T | null {
  for (const value of values) {
    if (predicate(value)) {
      return value;
    }
  }

  return null;
}

export function* rustFilter<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): IterableIterator<T> {
  for (const value of values) {
    if (predicate(value)) {
      yield value;
    }
  }
}

export function rustCollect<T>(
  values: Iterable<T>,
): T[] {
  return Array.from(values);
}

export function rustOkOr<T, const E>(
  value: T | null,
  error: E,
): RustResult<T, E> {
  return value === null
    ? { Err: error }
    : { Ok: value };
}

export function rustOptionMap<T, U>(
  value: T | null,
  mapper: (value: T) => U,
): U | null {
  return value === null ? null : mapper(value);
}

export function rustOptionUnwrap<T>(
  value: T | null,
): T {
  if (value === null) {
    throw new Error("called Option::unwrap on None");
  }

  return value;
}

export function rustOptionUnwrapOr<T>(
  value: T | null,
  fallback: T,
): T {
  return value === null ? fallback : value;
}

export function rustCheckedInteger<T extends number | bigint>(
  left: T,
  right: T,
  operator: "+" | "-",
  minimum: bigint,
  maximum: bigint,
  construct: (value: bigint) => T,
): T | null {
  const value = operator === "+"
    ? BigInt(left) + BigInt(right)
    : BigInt(left) - BigInt(right);

  if (value < minimum || value > maximum) {
    return null;
  }

  return construct(value);
}

export function rustMapGet<K, V>(
  entries: ReadonlyMap<K, V>,
  key: K,
): V | null {
  return entries.get(key) ?? null;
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

export function rustBTreeEntries<V>(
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

export function* rustSkip<T>(
  values: Iterable<T>,
  count: number,
): IterableIterator<T> {
  for (const value of values) {
    if (count > 0) {
      count--;

      continue;
    }

    yield value;
  }
}

export function rustSplitOnce(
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

export type RustParseIntError =
  | "Empty"
  | "InvalidDigit"
  | "PosOverflow"
  | "NegOverflow";

export function rustParseInteger<T extends number | bigint>(
  value: string,
  minimum: bigint,
  maximum: bigint,
  construct: (value: bigint) => T,
): RustResult<T, RustParseIntError> {
  if (value.length === 0) {
    return { Err: "Empty" };
  }

  if (!/^[+-]?[0-9]+$/.test(value)) {
    return { Err: "InvalidDigit" };
  }

  if (minimum === 0n && value.startsWith("-")) {
    return { Err: "InvalidDigit" };
  }

  const parsed = BigInt(value);

  if (parsed < minimum) {
    return { Err: "NegOverflow" };
  }

  if (parsed > maximum) {
    return { Err: "PosOverflow" };
  }

  return { Ok: construct(parsed) };
}

export function rustAndThen<T, E, U, F>(
  value: RustResult<T, E>,
  mapper: (value: T) => RustResult<U, F>,
): RustResult<U, E | F> {
  return "Err" in value ? value : mapper(value.Ok);
}

export function rustIndex<T>(
  values: readonly T[],
  index: number | bigint,
): T {
  const position = Number(index);

  if (
    !Number.isSafeInteger(position) ||
    position < 0 ||
    position >= values.length
  ) {
    throw new RangeError("Rust index out of bounds");
  }

  return values[position];
}

export function rustMap<T, U, E>(
  value: RustResult<T, E>,
  mapper: (value: T) => U,
): RustResult<U, E> {
  if ("Err" in value) {
    return value;
  }

  return {
    Ok: mapper(value.Ok),
  };
}

export function rustMapErr<T, E, F>(
  value: RustResult<T, E>,
  mapper: (error: E) => F,
): RustResult<T, F> {
  if ("Ok" in value) {
    return value;
  }

  return {
    Err: mapper(value.Err),
  };
}

export function rustUnwrap<T, E>(
  value: RustResult<T, E>,
): T {
  if ("Err" in value) {
    throw new Error(
      "called Result::unwrap on Err",
      { cause: value.Err },
    );
  }

  return value.Ok;
}

export function rustLen(
  value: { readonly length: number },
): Usize {
  return BigInt(value.length) as Usize;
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
  return Array.from(value);
}

export function rustUnwrapOr<T, E>(
  value: RustResult<T, E>,
  fallback: T,
): T {
  return "Ok" in value
    ? value.Ok
    : fallback;
}
"#;
}
