pub(crate) struct WebSocketHandshake;

impl WebSocketHandshake {
    pub(crate) const CONTENT: &'static str = r#"const MAX_HANDSHAKE_BYTES = 65_536;
const MAX_HANDSHAKE_HEADERS = 124;

async function acceptWebSocket(
  socket: Socket,
): Promise<SocketReader> {
  const reader = new SocketReader(socket);
  const head = (
    await reader.readUntil("\r\n\r\n", MAX_HANDSHAKE_BYTES)
  ).toString("utf8");

  const [requestLine, ...lines] = head.split("\r\n");
  const [method, target, protocol, ...rest] = (requestLine ?? "").split(" ");

  if (
    method === undefined ||
    target === undefined ||
    target === "" ||
    protocol === undefined ||
    rest.length > 0 ||
    !/^HTTP\/1\.[1-9]$/.test(protocol)
  ) {
    throw new Error("invalid HTTP request line");
  }

  if (lines.length > MAX_HANDSHAKE_HEADERS) {
    throw new Error("too many WebSocket handshake headers");
  }

  const headers = new Map<string, string[]>();

  for (const line of lines) {
    const colon = line.indexOf(":");
    const name = line.slice(0, colon).toLowerCase();

    if (colon <= 0 || name !== name.trim()) {
      throw new Error("invalid HTTP header");
    }

    headers.set(name, [...(headers.get(name) ?? []), line.slice(colon + 1).trim()]);
  }

  const [key, ...otherKeys] = headers.get("sec-websocket-key") ?? [];
  const tokens = (name: string): string[] =>
    (headers.get(name) ?? [])
      .flatMap((value) => value.split(","))
      .map((value) => value.trim().toLowerCase());

  if (
    method !== "GET" ||
    !tokens("upgrade").includes("websocket") ||
    !tokens("connection").includes("upgrade") ||
    headers.get("sec-websocket-version")?.join() !== "13" ||
    key === undefined ||
    !/^[A-Za-z0-9+/]{22}==$/.test(key) ||
    Buffer.from(key, "base64").length !== 16 ||
    Buffer.from(key, "base64").toString("base64") !== key ||
    otherKeys.length > 0
  ) {
    throw new Error("invalid WebSocket upgrade request");
  }

  const accept = createHash("sha1")
    .update(`${key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
    .digest("base64");

  socket.write(
    "HTTP/1.1 101 Switching Protocols\r\n" +
      "Upgrade: websocket\r\n" +
      "Connection: Upgrade\r\n" +
      `Sec-WebSocket-Accept: ${accept}\r\n` +
      "\r\n",
  );

  return reader;
}

"#;
}
