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

export function usize(value: number): Usize {
  if (
    !Number.isInteger(value) ||
    value < 0 ||
    value > 65535
  ) {
    throw new RangeError("value is outside the Rust usize range");
  }

  return value as Usize;
}
"#
            }

            32 => {
                r#"
declare const __rust_usize: unique symbol;

export type Usize = number & {
  readonly [__rust_usize]: "usize";
};

export function usize(value: number): Usize {
  if (
    !Number.isInteger(value) ||
    value < 0 ||
    value > 4294967295
  ) {
    throw new RangeError("value is outside the Rust usize range");
  }

  return value as Usize;
}
"#
            }

            64 => {
                r#"
declare const __rust_usize: unique symbol;

export type Usize = bigint & {
  readonly [__rust_usize]: "usize";
};

export function usize(value: bigint): Usize {
  if (
    value < 0n ||
    value > 18446744073709551615n
  ) {
    throw new RangeError("value is outside the Rust usize range");
  }

  return value as Usize;
}
"#
            }

            _ => {
                return Err(format!("unsupported Rust pointer width: {pointer_width}").into());
            }
        };

        Ok(definition.to_owned())
    }
}
