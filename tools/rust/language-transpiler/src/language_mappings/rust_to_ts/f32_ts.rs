pub(crate) struct F32Ts;

impl F32Ts {
    pub(crate) const NAME: &'static str = "F32";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_f32: unique symbol;

export type F32 = number & {
  readonly [__rust_f32]: "f32";
};

function constructF32(value: number): F32 {
  if (typeof value !== "number" || !Object.is(Math.fround(value), value)) {
    throw new RangeError("value is not exactly representable as Rust f32");
  }

  return value as F32;
}

function castFloat(value: number): F32 {
  if (typeof value !== "number") {
    throw new TypeError("Expected Rust floating-point value");
  }

  return constructF32(Math.fround(value));
}

function castInteger(value: number | bigint): F32 {
  if (
    typeof value !== "bigint" &&
    (typeof value !== "number" ||
      !Number.isSafeInteger(value))
  ) {
    throw new RangeError("Invalid Rust integer conversion");
  }

  const integer = BigInt(value);
  const negative = integer < 0n;
  const magnitude = negative ? -integer : integer;
  const bits = magnitude.toString(2).length;

  if (bits <= 24) {
    return constructF32(Number(integer));
  }

  const shift = BigInt(bits - 24);
  let significand = magnitude >> shift;
  const remainder = magnitude - (significand << shift);
  const halfway = 1n << (shift - 1n);

  if (
    remainder > halfway ||
    (remainder === halfway && (significand & 1n) !== 0n)
  ) {
    significand += 1n;
  }

  const rounded = Number(significand << shift);

  return constructF32(Math.fround(negative ? -rounded : rounded));
}

function arithmeticF32(
  left: F32,
  right: F32,
  operator: "+" | "-" | "*" | "/" | "%",
): F32 {
  const a = constructF32(left);
  const b = constructF32(right);

  let result: number;

  switch (operator) {
    case "+":
      result = a + b;
      break;
    case "-":
      result = a - b;
      break;
    case "*":
      result = a * b;
      break;
    case "/":
      result = a / b;
      break;
    case "%":
      result = a % b;
      break;
  }

  return constructF32(Math.fround(result));
}

function negateF32(value: F32): F32 {
  return constructF32(-constructF32(value));
}

export const f32 = Object.assign(
  constructF32,
  {
    castFloat,
    castInteger,
    arithmetic: arithmeticF32,
    negate: negateF32,
  },
);

"#;
}
