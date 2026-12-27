use crate::typescript_type::TypeScriptType;

pub(crate) struct TypeScriptRustRuntime;

impl TypeScriptRustRuntime {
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

    pub(crate) fn type_reference(ok: TypeScriptType, error: TypeScriptType) -> TypeScriptType {
        TypeScriptType::named("RustResult", vec![ok, error])
    }
}
