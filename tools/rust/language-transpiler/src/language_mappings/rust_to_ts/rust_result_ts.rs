use crate::ecosystem_ecmascript::TypeScriptType;

use crate::language_mappings::{RustRuntimeTs, RustTypeTranspiledIntoTs};

/* Rust Result<T, E>, declared by the Rust runtime support file. */
pub(crate) struct RustResultTs;

impl RustResultTs {
    pub(crate) const NAME: &'static str = "RustResult";

    pub(crate) fn of(
        ok: TypeScriptType<RustTypeTranspiledIntoTs>,
        error: TypeScriptType<RustTypeTranspiledIntoTs>,
    ) -> TypeScriptType<RustTypeTranspiledIntoTs> {
        TypeScriptType::<RustTypeTranspiledIntoTs>::external_named(
            RustRuntimeTs::MODULE,
            Self::NAME,
            vec![ok, error],
        )
    }

    pub(crate) const RUNTIME: &'static str = r#"export type RustResult<T, E> =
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
"#;
}
