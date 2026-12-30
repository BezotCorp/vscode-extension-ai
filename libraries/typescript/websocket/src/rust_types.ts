// Generated from canonical Rust types. Do not edit.

declare const __rust_u8: unique symbol;

export type U8 = number & {
  readonly [__rust_u8]: 'u8';
};

export function u8(value: number): U8 {
  if (!Number.isInteger(value) || value < 0 || value > 255) {
    throw new RangeError('value is outside the Rust u8 range');
  }

  return value as U8;
}

declare const __rust_usize: unique symbol;

export type Usize = bigint & {
  readonly [__rust_usize]: 'usize';
};

export function usize(value: bigint): Usize {
  if (value < 0n || value > 18446744073709551615n) {
    throw new RangeError('value is outside the Rust usize range');
  }

  return value as Usize;
}

declare const __rust_duration: unique symbol;

export type RustDuration = Readonly<{
  seconds: bigint;
  nanoseconds: number;
  readonly [__rust_duration]: 'std::time::Duration';
}>;

export function rustDuration(seconds: bigint, nanoseconds: number): RustDuration {
  if (seconds < 0n || seconds > 18446744073709551615n) {
    throw new RangeError('seconds is outside the Rust Duration range');
  }

  if (!Number.isInteger(nanoseconds) || nanoseconds < 0 || nanoseconds >= 1000000000) {
    throw new RangeError('nanoseconds is outside the Rust Duration range');
  }

  return {
    seconds,
    nanoseconds,
  } as RustDuration;
}

declare const __rust_socket_addr: unique symbol;

export type RustSocketAddr = string & {
  readonly [__rust_socket_addr]: 'std::net::SocketAddr';
};

export function rustSocketAddr(value: string): RustSocketAddr {
  /*
   * Rust SocketAddr accepts:
   *   IPv4:port
   *   [IPv6]:port
   *
   * Validation deliberately checks the canonical outer shape here.
   * Full IP validation can be strengthened independently later without
   * weakening the exposed TypeScript type.
   */
  const ipv4 = /^(?:\d{1,3}\.){3}\d{1,3}:(\d{1,5})$/;
  const ipv6 = /^\[[0-9A-Fa-f:.%]+\]:(\d{1,5})$/;

  const match = ipv4.exec(value) ?? ipv6.exec(value);

  if (match === null) {
    throw new TypeError('value is not a valid Rust SocketAddr representation');
  }

  const port = Number(match[1]);

  if (!Number.isInteger(port) || port < 0 || port > 65535) {
    throw new RangeError('SocketAddr port is outside the Rust u16 range');
  }

  return value as RustSocketAddr;
}
