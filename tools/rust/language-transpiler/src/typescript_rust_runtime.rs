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
    throw new RustResultFailure(value.Err);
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
