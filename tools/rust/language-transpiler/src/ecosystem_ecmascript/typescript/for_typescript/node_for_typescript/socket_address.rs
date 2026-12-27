pub(crate) struct SocketAddress;

impl SocketAddress {
    pub(crate) const CONTENT: &'static str = r#"function parseSocketAddress(
  address: string,
): { host: string; port: number } {
  const value = String(address);
  const separator = value.lastIndexOf(":");

  if (separator < 0) {
    throw new TypeError("invalid socket address");
  }

  const rawHost = value.slice(0, separator);
  const host =
    rawHost.startsWith("[") && rawHost.endsWith("]")
      ? rawHost.slice(1, -1)
      : rawHost;

  return {
    host,
    port: Number(value.slice(separator + 1)),
  };
}

"#;
}
