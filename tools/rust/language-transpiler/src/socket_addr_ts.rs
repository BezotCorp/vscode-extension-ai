pub(crate) struct SocketAddrTs;

impl SocketAddrTs {
    pub(crate) const NAME: &'static str = "RustSocketAddr";

    pub(crate) const TYPE: &'static str = r#"
declare const __rust_socket_addr: unique symbol;

export type RustSocketAddr = string & {
  readonly [__rust_socket_addr]: "std::net::SocketAddr";
};

export function rustSocketAddr(
  value: string,
): RustSocketAddr {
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
    throw new TypeError(
      "value is not a valid Rust SocketAddr representation",
    );
  }

  const port = Number(match[1]);

  if (
    !Number.isInteger(port) ||
    port < 0 ||
    port > 65535
  ) {
    throw new RangeError(
      "SocketAddr port is outside the Rust u16 range",
    );
  }

  return value as RustSocketAddr;
}
"#;
}
