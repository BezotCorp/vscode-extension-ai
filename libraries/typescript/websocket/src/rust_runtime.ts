import type { U8, Usize } from "./rust_types.js";
import { u8, usize } from "./rust_types.js";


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

export function rustTry<T, E>(
  value: RustResult<T, E>,
): T {
  if ("Err" in value) {
    throw new RustResultFailure(value.Err);
  }

  return value.Ok;
}

export function rustAndThen<T, E, U>(
  value: RustResult<T, E>,
  mapper: (value: T) => RustResult<U, E>,
): RustResult<U, E> {
  return "Err" in value ? value : mapper(value.Ok);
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

export function rustUnwrapOr<T, E>(
  value: RustResult<T, E>,
  fallback: T,
): T {
  return "Ok" in value
    ? value.Ok
    : fallback;
}

export function rustResultUnwrapOrElse<T, E>(
  value: RustResult<T, E>,
  fallback: (error: E) => T,
): T {
  return "Ok" in value ? value.Ok : fallback(value.Err);
}

export function rustResultOrElse<T, E, F>(
  value: RustResult<T, E>,
  fallback: (error: E) => RustResult<T, F>,
): RustResult<T, F> {
  return "Ok" in value ? value : fallback(value.Err);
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

export function rustOkOr<T, const E>(
  value: T | null,
  error: E,
): RustResult<T, E> {
  return value === null
    ? { Err: error }
    : { Ok: value };
}

export function rustOkOrElse<T, E>(
  value: T | null,
  error: () => E,
): RustResult<T, E> {
  return value === null
    ? { Err: error() }
    : { Ok: value };
}

export function rustOptionUnwrapOrElse<T>(
  value: T | null,
  fallback: () => T,
): T {
  return value === null ? fallback() : value;
}

export function rustOptionAndThen<T, U>(
  value: T | null,
  mapper: (value: T) => U | null,
): U | null {
  return value === null ? null : mapper(value);
}

export function rustOptionOrElse<T>(
  value: T | null,
  fallback: () => T | null,
): T | null {
  return value === null ? fallback() : value;
}

export function rustOptionFilter<T>(
  value: T | null,
  predicate: (value: T) => boolean,
): T | null {
  return value !== null && predicate(value) ? value : null;
}

export function rustOptionOr<T>(
  value: T | null,
  fallback: T | null,
): T | null {
  return value === null ? fallback : value;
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


export function rustVecGet<T>(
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


export function rustTake<T>(
  values: Iterable<T>,
  count: number | bigint,
): IterableIterator<T> {
  const limit = BigInt(usize.fromInteger(count));

  return (function* (): IterableIterator<T> {
    let remaining = limit;

    if (remaining === 0n) {
      return;
    }

    const iterator = values[Symbol.iterator]();

    while (remaining > 0n) {
      const item = iterator.next();

      if (item.done) {
        return;
      }

      remaining--;
      yield item.value;
    }
  })();
}

export function rustCount<T>(
  values: Iterable<T>,
): Usize {
  let count = 0n;
  const iterator = values[Symbol.iterator]();

  while (!iterator.next().done) {
    count++;
  }

  return usize.fromInteger(count);
}

export function rustAny<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): boolean {
  const iterator = values[Symbol.iterator]();

  while (true) {
    const item = iterator.next();

    if (item.done) {
      return false;
    }

    if (predicate(item.value)) {
      return true;
    }
  }
}

export function rustAll<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): boolean {
  const iterator = values[Symbol.iterator]();

  while (true) {
    const item = iterator.next();

    if (item.done) {
      return true;
    }

    if (!predicate(item.value)) {
      return false;
    }
  }
}

export function rustNext<T>(
  values: Iterator<T>,
): T | null {
  const item = values.next();

  return item.done ? null : item.value;
}

export function rustFind<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): T | null {
  const iterator = values[Symbol.iterator]();

  while (true) {
    const item = iterator.next();

    if (item.done) {
      return null;
    }

    if (predicate(item.value)) {
      return item.value;
    }
  }
}

export function* rustFilter<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): IterableIterator<T> {
  const iterator = values[Symbol.iterator]();

  while (true) {
    const item = iterator.next();

    if (item.done) {
      return;
    }

    if (predicate(item.value)) {
      yield item.value;
    }
  }
}

export function rustCollect<T>(
  values: Iterable<T>,
): T[] {
  return Array.from(values);
}

export function rustSkip<T>(
  values: Iterable<T>,
  count: number | bigint,
): IterableIterator<T> {
  const limit = BigInt(usize.fromInteger(count));

  return (function* (): IterableIterator<T> {
    let remaining = limit;
    const iterator = values[Symbol.iterator]();

    while (remaining > 0n) {
      if (iterator.next().done) {
        return;
      }

      remaining--;
    }

    while (true) {
      const item = iterator.next();

      if (item.done) {
        return;
      }

      yield item.value;
    }
  })();
}


export function rustMapGet<K, V>(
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

export function rustCompareStrings(left: string, right: string): number {
  const encoder = new TextEncoder();
  const a = encoder.encode(left);
  const b = encoder.encode(right);

  for (let index = 0; index < Math.min(a.length, b.length); index++) {
    if (a[index] !== b[index]) {
      return a[index] - b[index];
    }
  }

  return a.length - b.length;
}

function rustPositional(value: number): string {
  const text = String(value);
  const exponential = /^(-?)(\d)(?:\.(\d+))?e([+-]\d+)$/.exec(text);

  if (exponential === null) {
    return text;
  }

  const [, sign, first, rest = "", exponent] = exponential;
  const digits = first + rest;
  const point = 1 + Number(exponent);

  return point <= 0
    ? `${sign}0.${"0".repeat(-point)}${digits}`
    : `${sign}${digits}${"0".repeat(Math.max(0, point - digits.length))}`;
}

/* The number whose digits are the shortest ones for this f32. */
function rustSingleDigits(value: number): number {
  for (let precision = 1; precision < 10; precision++) {
    const candidate = Number(value.toPrecision(precision));

    if (Math.fround(candidate) === value) {
      return candidate;
    }
  }

  return value;
}

function rustFormatFloat(value: number, debug: boolean): string {
  if (!Number.isFinite(value)) {
    return Number.isNaN(value) ? "NaN" : value > 0 ? "inf" : "-inf";
  }

  if (Object.is(value, -0)) {
    return debug ? "-0.0" : "-0";
  }

  const magnitude = Math.abs(value);

  if (debug && magnitude !== 0 && (magnitude < 1e-5 || magnitude >= 1e16)) {
    return value.toExponential().replace("e+", "e");
  }

  const text = rustPositional(value);

  return debug && !text.includes(".") ? `${text}.0` : text;
}

export function rustDisplayFloat(value: number): string {
  return rustFormatFloat(value, false);
}

export function rustDebugFloat(value: number): string {
  return rustFormatFloat(value, true);
}

export function rustDisplaySingle(value: number): string {
  return rustFormatFloat(rustSingleDigits(value), false);
}

export function rustDebugSingle(value: number): string {
  return rustFormatFloat(rustSingleDigits(value), true);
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

  if (!/^[+-]?[0-9]+(?![\s\S])/.test(value)) {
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


export function rustLen(
  value: string | { readonly length: number } | { readonly size: number },
): Usize {
  if (typeof value === "string") {
    return usize.fromInteger(new TextEncoder().encode(value).length);
  }

  return usize.fromInteger("size" in value ? value.size : value.length);
}
