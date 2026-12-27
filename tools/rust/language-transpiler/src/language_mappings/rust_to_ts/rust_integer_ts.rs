pub(crate) struct RustIntegerTs;

impl RustIntegerTs {
    pub(crate) const RUNTIME: &'static str = r#"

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
"#;
    pub(crate) const OPERATIONS: &'static str = r#"
function rustIntegerOperations<T extends number | bigint>(
  construct: (value: number | bigint) => T,
  validate: (value: T) => T,
  width: number,
  signed: boolean,
) {
  const minimum = signed ? -(1n << BigInt(width - 1)) : 0n;
  const maximum = signed
    ? (1n << BigInt(width - 1)) - 1n
    : (1n << BigInt(width)) - 1n;

  function castInteger(value: number | bigint): T {
    if (
      typeof value !== "bigint" &&
      (typeof value !== "number" ||
        !Number.isSafeInteger(value))
    ) {
      throw new RangeError("Invalid Rust integer conversion");
    }

    const integer = BigInt(value);

    return construct(
      signed
        ? BigInt.asIntN(width, integer)
        : BigInt.asUintN(width, integer),
    );
  }

  function castFloat(value: number): T {
    if (typeof value !== "number") {
      throw new TypeError("Expected Rust floating-point value");
    }

    if (Number.isNaN(value)) {
      return construct(0n);
    }

    if (value === Infinity) {
      return construct(maximum);
    }

    if (value === -Infinity) {
      return construct(minimum);
    }

    const integer = BigInt(Math.trunc(value));

    return construct(
      integer < minimum
        ? minimum
        : integer > maximum
          ? maximum
          : integer,
    );
  }

  function castBoolean(value: boolean): T {
    if (typeof value !== "boolean") {
      throw new TypeError("Expected Rust boolean");
    }

    return construct(value ? 1n : 0n);
  }

  type ArithmeticOperator = "+" | "-" | "*" | "/" | "%";

  function calculate(
    a: bigint,
    b: bigint,
    operator: ArithmeticOperator,
  ): bigint | null {

    if (operator === "/" || operator === "%") {
      if (b === 0n || (signed && a === minimum && b === -1n)) {
        return null;
      }
    }

    let result: bigint;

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

    return result < minimum || result > maximum
      ? null
      : result;
  }

  function checked(
    left: T,
    right: T,
    operator: ArithmeticOperator,
  ): T | null {
    const result = calculate(
      BigInt(validate(left)),
      BigInt(validate(right)),
      operator,
    );

    return result === null ? null : construct(result);
  }

  function fromInteger(value: number | bigint): T {
    if (
      typeof value !== "bigint" &&
      (typeof value !== "number" ||
        !Number.isSafeInteger(value))
    ) {
      throw new RangeError("Invalid Rust integer");
    }

    const integer = BigInt(value);

    if (integer < minimum || integer > maximum) {
      throw new RangeError("Rust integer out of bounds");
    }

    return construct(integer);
  }

  function arithmetic(
    left: T,
    right: T,
    operator: ArithmeticOperator,
  ): T {
    const a = BigInt(validate(left));
    const b = BigInt(validate(right));
    const result = calculate(a, b, operator);

    if (result === null) {
      throw new RangeError("Invalid Rust integer arithmetic");
    }

    return construct(result);
  }

  function compare(
    left: T,
    right: T,
  ): number {
    const a = BigInt(validate(left));
    const b = BigInt(validate(right));

    return a < b ? -1 : a > b ? 1 : 0;
  }

  function negate(value: T): T {
    const integer = BigInt(validate(value));

    if (!signed || integer === minimum) {
      throw new RangeError("Invalid Rust integer negation");
    }

    return construct(-integer);
  }

  function fromUnsignedAbs(value: number | bigint): T {
    if (signed) {
      throw new TypeError("Unsigned absolute value requires an unsigned destination");
    }

    if (
      typeof value !== "bigint" &&
      (typeof value !== "number" || !Number.isSafeInteger(value))
    ) {
      throw new TypeError("Invalid Rust integer");
    }

    const expectedRepresentation = width <= 32
      ? "number"
      : "bigint";

    if (typeof value !== expectedRepresentation) {
      throw new TypeError("Invalid signed Rust integer representation");
    }

    const integer = BigInt(value);
    const signedMinimum = -(1n << BigInt(width - 1));
    const signedMaximum = -signedMinimum - 1n;

    if (integer < signedMinimum || integer > signedMaximum) {
      throw new RangeError("Invalid signed Rust integer");
    }

    return construct(integer < 0n ? -integer : integer);
  }

  function bitwiseNot(value: T): T {
    return castInteger(~BigInt(validate(value)));
  }

  function bitwise(
    left: T,
    right: T,
    operator: "&" | "|" | "^",
  ): T {
    const a = BigInt(validate(left));
    const b = BigInt(validate(right));

    switch (operator) {
      case "&":
        return construct(a & b);
      case "|":
        return construct(a | b);
      case "^":
        return construct(a ^ b);
    }
  }

  function shift(
    left: T,
    right: number | bigint,
    operator: "<<" | ">>",
  ): T {
    const value = BigInt(validate(left));

    if (
      typeof right !== "bigint" &&
      (typeof right !== "number" ||
        !Number.isSafeInteger(right))
    ) {
      throw new RangeError("Invalid Rust shift operand");
    }

    const count = BigInt(right);

    if (count < 0n || count >= BigInt(width)) {
      throw new RangeError("Rust shift count out of bounds");
    }

    return operator === "<<"
      ? castInteger(value << count)
      : construct(value >> count);
  }

  return {
    fromInteger,
    arithmetic,
    compare,
    negate,
    bitwiseNot,
    fromUnsignedAbs,
    bitwise,
    shift,
    castInteger,
    castFloat,
    castBoolean,
    checkedAdd: (left: T, right: T) => checked(left, right, "+"),
    checkedSub: (left: T, right: T) => checked(left, right, "-"),
    checkedMul: (left: T, right: T) => checked(left, right, "*"),
    checkedDiv: (left: T, right: T) => checked(left, right, "/"),
    checkedRem: (left: T, right: T) => checked(left, right, "%"),
  };
}
"#;
}
