pub(crate) struct RustStringTs;

impl RustStringTs {
    pub(crate) const RUNTIME: &'static str = r#"export function rustSplitOnce(
  value: string,
  separator: string,
): [string, string] | null {
  const index = value.indexOf(separator);

  if (index < 0) {
    return null;
  }

  return [
    value.slice(0, index),
    value.slice(index + separator.length),
  ];
}

export function rustCompareStrings(left: string, right: string): number {
  const encoder = new TextEncoder();
  const a = encoder.encode(left);
  const b = encoder.encode(right);

  for (let index = 0; index < Math.min(a.length, b.length); index++) {
    if (a[index] !== b[index]) {
      return a[index] - b[index];
    }
  }

  return a.length - b.length;
}

function rustPositional(value: number): string {
  const text = String(value);
  const exponential = /^(-?)(\d)(?:\.(\d+))?e([+-]\d+)$/.exec(text);

  if (exponential === null) {
    return text;
  }

  const [, sign, first, rest = "", exponent] = exponential;
  const digits = first + rest;
  const point = 1 + Number(exponent);

  return point <= 0
    ? `${sign}0.${"0".repeat(-point)}${digits}`
    : `${sign}${digits}${"0".repeat(Math.max(0, point - digits.length))}`;
}

/* The number whose digits are the shortest ones for this f32. */
function rustSingleDigits(value: number): number {
  for (let precision = 1; precision < 10; precision++) {
    const candidate = Number(value.toPrecision(precision));

    if (Math.fround(candidate) === value) {
      return candidate;
    }
  }

  return value;
}

function rustFormatFloat(value: number, debug: boolean): string {
  if (!Number.isFinite(value)) {
    return Number.isNaN(value) ? "NaN" : value > 0 ? "inf" : "-inf";
  }

  if (Object.is(value, -0)) {
    return debug ? "-0.0" : "-0";
  }

  const magnitude = Math.abs(value);

  if (debug && magnitude !== 0 && (magnitude < 1e-5 || magnitude >= 1e16)) {
    return value.toExponential().replace("e+", "e");
  }

  const text = rustPositional(value);

  return debug && !text.includes(".") ? `${text}.0` : text;
}

export function rustDisplayFloat(value: number): string {
  return rustFormatFloat(value, false);
}

export function rustDebugFloat(value: number): string {
  return rustFormatFloat(value, true);
}

export function rustDisplaySingle(value: number): string {
  return rustFormatFloat(rustSingleDigits(value), false);
}

export function rustDebugSingle(value: number): string {
  return rustFormatFloat(rustSingleDigits(value), true);
}
"#;
}
