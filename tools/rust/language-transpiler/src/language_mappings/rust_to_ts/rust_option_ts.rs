pub(crate) struct RustOptionTs;

impl RustOptionTs {
    pub(crate) const RUNTIME: &'static str = r#"export class RustOptionBoundary {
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
"#;
}
