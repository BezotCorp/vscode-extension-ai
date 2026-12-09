use std::error::Error;

pub(crate) struct IsizeTs;

impl IsizeTs {
    pub(crate) const NAME: &'static str = "Isize";

    pub(crate) fn definition(pointer_width: u16) -> Result<String, Box<dyn Error>> {
        let definition = match pointer_width {
            16 => {
                r#"
declare const __rust_isize: unique symbol;

export type Isize = number & {
  readonly [__rust_isize]: "isize";
};

export function isize(value: number): Isize {
  if (
    !Number.isInteger(value) ||
    value < -32768 ||
    value > 32767
  ) {
    throw new RangeError("value is outside the Rust isize range");
  }

  return value as Isize;
}
"#
            }

            32 => {
                r#"
declare const __rust_isize: unique symbol;

export type Isize = number & {
  readonly [__rust_isize]: "isize";
};

export function isize(value: number): Isize {
  if (
    !Number.isInteger(value) ||
    value < -2147483648 ||
    value > 2147483647
  ) {
    throw new RangeError("value is outside the Rust isize range");
  }

  return value as Isize;
}
"#
            }

            64 => {
                r#"
declare const __rust_isize: unique symbol;

export type Isize = bigint & {
  readonly [__rust_isize]: "isize";
};

export function isize(value: bigint): Isize {
  if (
    value < -9223372036854775808n ||
    value > 9223372036854775807n
  ) {
    throw new RangeError("value is outside the Rust isize range");
  }

  return value as Isize;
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
