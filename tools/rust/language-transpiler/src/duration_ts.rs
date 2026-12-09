pub(crate) struct DurationTs;

impl DurationTs {
    pub(crate) const NAME: &'static str = "RustDuration";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_duration: unique symbol;

export type RustDuration = Readonly<{
  seconds: bigint;
  nanoseconds: number;
  readonly [__rust_duration]: "std::time::Duration";
}>;

export function rustDuration(
  seconds: bigint,
  nanoseconds: number,
): RustDuration {
  if (
    seconds < 0n ||
    seconds > 18446744073709551615n
  ) {
    throw new RangeError(
      "seconds is outside the Rust Duration range",
    );
  }

  if (
    !Number.isInteger(nanoseconds) ||
    nanoseconds < 0 ||
    nanoseconds >= 1000000000
  ) {
    throw new RangeError(
      "nanoseconds is outside the Rust Duration range",
    );
  }

  return {
    seconds,
    nanoseconds,
  } as RustDuration;
}
"#;
}
