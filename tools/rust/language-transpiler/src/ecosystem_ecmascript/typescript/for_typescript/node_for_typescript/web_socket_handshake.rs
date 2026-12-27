pub(crate) struct WebSocketHandshake;

impl WebSocketHandshake {
    pub(crate) const CONTENT: &'static str = r#"async function acceptWebSocket(
  socket: Socket,
): Promise<SocketReader> {
  const reader = new SocketReader(socket);
  const head = (await reader.readUntil("\r\n\r\n")).toString(
    "utf8",
  );

  const [requestLine, ...lines] = head.split("\r\n");
  const [method, , protocol] = (requestLine ?? "").split(" ");

  if (
    method === undefined ||
    protocol === undefined ||
    !protocol.startsWith("HTTP/")
  ) {
    throw new Error("invalid HTTP request line");
  }

  const headers = new Map<string, string>();

  for (const line of lines) {
    const colon = line.indexOf(":");

    if (colon <= 0) {
      throw new Error("invalid HTTP header");
    }

    headers.set(
      line.slice(0, colon).trim().toLowerCase(),
      line.slice(colon + 1).trim(),
    );
  }

  const key = headers.get("sec-websocket-key");
  const upgrade = headers.get("upgrade")?.toLowerCase();
  const connection = headers
    .get("connection")
    ?.toLowerCase()
    .split(",")
    .map((value) => value.trim());

  if (
    method !== "GET" ||
    upgrade !== "websocket" ||
    connection === undefined ||
    !connection.includes("upgrade") ||
    key === undefined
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
