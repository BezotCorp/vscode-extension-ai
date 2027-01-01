use std::error::Error;

pub(crate) struct UsizeTs;

impl UsizeTs {
    pub(crate) const NAME: &'static str = "Usize";

    pub(crate) fn definition(pointer_width: u16) -> Result<String, Box<dyn Error>> {
        let definition = match pointer_width {
            16 => {
                r#"
declare const __rust_usize: unique symbol;

export type Usize = number & {
  readonly [__rust_usize]: "usize";
};

function constructUsize(value: number): Usize {
  if (
    !Number.isInteger(value) ||
    value < 0 ||
    value > 65535
  ) {
    throw new RangeError("value is outside the Rust usize range");
  }

  return (value === 0 ? 0 : value) as Usize;
}


export const usize = Object.assign(
  constructUsize,
  rustIntegerOperations<Usize>(
    (value) => constructUsize(Number(value)),
    constructUsize,
    16,
    false,
  ),
);

export function rustUsizeFromLength(
  value: number | bigint,
): Usize {
  return usize.fromInteger(value);
}
"#
            }

            32 => {
                r#"
declare const __rust_usize: unique symbol;

export type Usize = number & {
  readonly [__rust_usize]: "usize";
};

function constructUsize(value: number): Usize {
  if (
    !Number.isInteger(value) ||
    value < 0 ||
    value > 4294967295
  ) {
    throw new RangeError("value is outside the Rust usize range");
  }

  return (value === 0 ? 0 : value) as Usize;
}


export const usize = Object.assign(
  constructUsize,
  rustIntegerOperations<Usize>(
    (value) => constructUsize(Number(value)),
    constructUsize,
    32,
    false,
  ),
);

export function rustUsizeFromLength(
  value: number | bigint,
): Usize {
  return usize.fromInteger(value);
}
"#
            }

            64 => {
                r#"
declare const __rust_usize: unique symbol;

export type Usize = bigint & {
  readonly [__rust_usize]: "usize";
};

function constructUsize(value: bigint): Usize {
  if (typeof value !== "bigint") {
    throw new TypeError("Expected bigint for Rust usize");
  }

  if (
    value < 0n ||
    value > 18446744073709551615n
  ) {
    throw new RangeError("value is outside the Rust usize range");
  }

  return value as Usize;
}


export const usize = Object.assign(
  constructUsize,
  rustIntegerOperations<Usize>(
    (value) => constructUsize(BigInt(value)),
    constructUsize,
    64,
    false,
  ),
);

export function rustUsizeFromLength(
  value: number | bigint,
): Usize {
  return usize.fromInteger(value);
}
"#
            }

            _ => {
                return Err(format!("unsupported Rust pointer width: {pointer_width}").into());
            }
        };

        Ok(definition.to_owned())
    }

    pub(crate) const RUNTIME: &'static str = r#"export function rustLen(
  value: string | { readonly length: number } | { readonly size: number },
): Usize {
  if (typeof value === "string") {
    return usize.fromInteger(new TextEncoder().encode(value).length);
  }

  return usize.fromInteger("size" in value ? value.size : value.length);
}
"#;
}
