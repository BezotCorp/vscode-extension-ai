pub(crate) struct TypeScriptNodeRuntime;

impl TypeScriptNodeRuntime {
    pub(crate) const MODULE: &'static str = "./node_runtime";
    pub(crate) const PATH: &'static str = "src/node_runtime.ts";

    pub(crate) const HELPERS: &'static [&'static str] = &[
        "acceptWebSocketWithConfig",
        "bytesFrom",
        "rustIpIsLoopback",
        "rustSocketAddrIp",
        "rustSocketAddrNew",
        "rustTimeout",
        "utf8BytesFrom",
        "NodeTcpListener",
        "NodeWebSocketConfig",
    ];

    pub(crate) const CONTENT: &'static str = r#"import { createHash } from "node:crypto";
import {
  createServer,
  type Server,
  type Socket,
} from "node:net";

import type { RustResult } from "./rust_runtime";
import {
  rustSocketAddr,
  type RustDuration,
  type RustSocketAddr,
} from "./rust_types";

export type Bytes = Uint8Array;
export type Utf8Bytes = string;

export function bytesFrom(
  value: Uint8Array | ArrayLike<number>,
): Bytes {
  return Uint8Array.from(value);
}

export function utf8BytesFrom(
  value: string | Uint8Array,
): Utf8Bytes {
  return typeof value === "string"
    ? value
    : new TextDecoder().decode(value);
}

function ok<T>(value: T): RustResult<T, Error> {
  return { Ok: value };
}

function err<T = never>(
  error: unknown,
): RustResult<T, Error> {
  return {
    Err:
      error instanceof Error
        ? error
        : new Error(String(error)),
  };
}

function parseSocketAddress(
  address: RustSocketAddr,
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

function socketAddress(
  host: string,
  port: number,
): RustSocketAddr {
  return rustSocketAddr(
    host.includes(":")
      ? `[${host}]:${port}`
      : `${host}:${port}`,
  );
}

export function rustSocketAddrNew(
  address: string,
  port: number | bigint,
): RustSocketAddr {
  return socketAddress(address, Number(port));
}

export function rustSocketAddrIp(
  address: RustSocketAddr,
): string {
  return parseSocketAddress(address).host;
}

export function rustIpIsLoopback(address: string): boolean {
  return (
    address === "::1" ||
    address.startsWith("127.") ||
    address.startsWith("::ffff:127.")
  );
}

/*
 * Buffers a socket permanently so no byte is lost between two reads.
 */
class SocketReader {
  private buffer: Buffer = Buffer.alloc(0);
  private ended = false;
  private failure: Error | null = null;
  private wake: (() => void) | null = null;

  public constructor(socket: Socket) {
    socket.on("data", (chunk: Buffer) => {
      this.buffer = Buffer.concat([this.buffer, chunk]);
      this.notify();
    });

    socket.on("end", () => {
      this.ended = true;
      this.notify();
    });

    socket.on("close", () => {
      this.ended = true;
      this.notify();
    });

    socket.on("error", (error: Error) => {
      this.failure = error;
      this.notify();
    });
  }

  public async read(count: number): Promise<Buffer | null> {
    while (this.buffer.length < count) {
      if (!(await this.waitForData())) {
        return null;
      }
    }

    const result = Buffer.from(this.buffer.subarray(0, count));
    this.buffer = this.buffer.subarray(count);

    return result;
  }

  public async readUntil(
    delimiter: string,
  ): Promise<Buffer> {
    for (;;) {
      const index = this.buffer.indexOf(delimiter);

      if (index >= 0) {
        const head = Buffer.from(
          this.buffer.subarray(0, index),
        );
        this.buffer = this.buffer.subarray(
          index + delimiter.length,
        );

        return head;
      }

      if (!(await this.waitForData())) {
        throw new Error(
          "connection closed during WebSocket handshake",
        );
      }
    }
  }

  private notify(): void {
    const wake = this.wake;
    this.wake = null;
    wake?.();
  }

  private async waitForData(): Promise<boolean> {
    if (this.failure !== null) {
      throw this.failure;
    }

    if (this.ended) {
      return false;
    }

    await new Promise<void>((resolve) => {
      this.wake = resolve;
    });

    if (this.failure !== null) {
      throw this.failure;
    }

    return true;
  }
}

type NodeConnection = [Socket, RustSocketAddr];

export class NodeTcpListener {
  private readonly pending: NodeConnection[] = [];

  private readonly waiters: Array<
    (result: RustResult<NodeConnection, Error>) => void
  > = [];

  private constructor(private readonly server: Server) {
    this.server.on("connection", (socket) => {
      const host = socket.remoteAddress;
      const port = socket.remotePort;
      const waiter = this.waiters.shift();

      if (host === undefined || port === undefined) {
        socket.destroy();
        waiter?.(
          err(new Error("TCP peer address is unavailable")),
        );

        return;
      }

      const connection: NodeConnection = [
        socket,
        socketAddress(host, port),
      ];

      if (waiter === undefined) {
        this.pending.push(connection);
      } else {
        waiter(ok(connection));
      }
    });
  }

  public static async bind(
    address: RustSocketAddr | readonly [string, number | bigint],
  ): Promise<RustResult<NodeTcpListener, Error>> {
    let parsed: { host: string; port: number };

    try {
      parsed =
        typeof address === "string"
          ? parseSocketAddress(address)
          : { host: address[0], port: Number(address[1]) };
    } catch (error) {
      return err(error);
    }

    const server = createServer();
    const listener = new NodeTcpListener(server);

    return await new Promise((resolve) => {
      server.once("error", (error: Error) => {
        resolve(err(error));
      });

      server.listen(parsed, () => {
        server.removeAllListeners("error");
        resolve(ok(listener));
      });
    });
  }

  public localAddr(): RustResult<RustSocketAddr, Error> {
    const address = this.server.address();

    if (address === null || typeof address === "string") {
      return err(
        new Error("TCP listener has no IP socket address"),
      );
    }

    return ok(socketAddress(address.address, address.port));
  }

  public async accept(): Promise<
    RustResult<NodeConnection, Error>
  > {
    const pending = this.pending.shift();

    if (pending !== undefined) {
      return ok(pending);
    }

    return await new Promise((resolve) => {
      this.waiters.push(resolve);
    });
  }
}

export class NodeWebSocketConfig {
  public max_message_size: bigint | null = null;
  public max_frame_size: bigint | null = null;

  public static default(): NodeWebSocketConfig {
    return new NodeWebSocketConfig();
  }

  public maxMessageSize(
    value: bigint | null,
  ): NodeWebSocketConfig {
    this.max_message_size = value;

    return this;
  }

  public maxFrameSize(
    value: bigint | null,
  ): NodeWebSocketConfig {
    this.max_frame_size = value;

    return this;
  }
}

export type NodeWebSocketMessage =
  | { Text: string }
  | { Binary: Uint8Array }
  | { Ping: Uint8Array }
  | { Pong: Uint8Array }
  | { Close: Uint8Array | null }
  | { Frame: Uint8Array };

export class NodeWebSocketStream {
  public constructor(
    private readonly socket: Socket,
    private readonly config: NodeWebSocketConfig,
    private readonly reader: SocketReader,
  ) {}

  public async next(): Promise<
    RustResult<NodeWebSocketMessage | null, Error>
  > {
    try {
      const frame = await this.readFrame();

      if (frame === null) {
        return ok(null);
      }

      const payload = new Uint8Array(frame.payload);

      switch (frame.opcode) {
        case 0x1:
          return ok({ Text: frame.payload.toString("utf8") });
        case 0x2:
          return ok({ Binary: payload });
        case 0x8:
          return ok({
            Close: payload.length === 0 ? null : payload,
          });
        case 0x9:
          return ok({ Ping: payload });
        case 0xa:
          return ok({ Pong: payload });
        default:
          return ok({ Frame: payload });
      }
    } catch (error) {
      return err(error);
    }
  }

  public async send(
    message: NodeWebSocketMessage,
  ): Promise<RustResult<null, Error>> {
    try {
      if ("Text" in message) {
        await this.writeFrame(0x1, Buffer.from(message.Text, "utf8"));
      } else if ("Binary" in message) {
        await this.writeFrame(0x2, Buffer.from(message.Binary));
      } else if ("Ping" in message) {
        await this.writeFrame(0x9, Buffer.from(message.Ping));
      } else if ("Pong" in message) {
        await this.writeFrame(0xa, Buffer.from(message.Pong));
      } else if ("Close" in message) {
        await this.writeFrame(
          0x8,
          message.Close === null
            ? Buffer.alloc(0)
            : Buffer.from(message.Close),
        );
        this.socket.end();
      } else {
        return err(
          new Error(
            "raw WebSocket frame sending is unsupported",
          ),
        );
      }

      return ok(null);
    } catch (error) {
      return err(error);
    }
  }

  public async close(
    _frame: unknown = null,
  ): Promise<RustResult<null, Error>> {
    return await this.send({ Close: null });
  }

  private async readFrame(): Promise<{
    opcode: number;
    payload: Buffer;
  } | null> {
    const header = await this.reader.read(2);

    if (header === null) {
      return null;
    }

    const opcode = header[0] & 0x0f;
    const masked = (header[1] & 0x80) !== 0;
    let length = BigInt(header[1] & 0x7f);

    if (length === 126n) {
      const extended = await this.require(2, "frame length");
      length = BigInt(extended.readUInt16BE(0));
    } else if (length === 127n) {
      const extended = await this.require(8, "frame length");
      length = extended.readBigUInt64BE(0);
    }

    const limit = [
      this.config.max_frame_size,
      this.config.max_message_size,
    ];

    for (const maximum of limit) {
      if (maximum !== null && length > maximum) {
        throw new Error(
          "WebSocket frame exceeds configured maximum",
        );
      }
    }

    if (length > BigInt(Number.MAX_SAFE_INTEGER)) {
      throw new Error("WebSocket frame is too large");
    }

    if (!masked) {
      throw new Error("client WebSocket frames must be masked");
    }

    const mask = await this.require(4, "frame mask");
    const payload = await this.require(
      Number(length),
      "frame payload",
    );

    for (let index = 0; index < payload.length; index += 1) {
      payload[index] ^= mask[index % 4];
    }

    return { opcode, payload };
  }

  private async require(
    count: number,
    what: string,
  ): Promise<Buffer> {
    const value = await this.reader.read(count);

    if (value === null) {
      throw new Error(`unexpected EOF in ${what}`);
    }

    return value;
  }

  private async writeFrame(
    opcode: number,
    payload: Buffer,
  ): Promise<void> {
    let header: Buffer;

    if (payload.length < 126) {
      header = Buffer.from([0x80 | opcode, payload.length]);
    } else if (payload.length <= 0xffff) {
      header = Buffer.alloc(4);
      header[0] = 0x80 | opcode;
      header[1] = 126;
      header.writeUInt16BE(payload.length, 2);
    } else {
      header = Buffer.alloc(10);
      header[0] = 0x80 | opcode;
      header[1] = 127;
      header.writeBigUInt64BE(BigInt(payload.length), 2);
    }

    await new Promise<void>((resolve, reject) => {
      this.socket.write(
        Buffer.concat([header, payload]),
        (error) => {
          if (error === undefined || error === null) {
            resolve();
          } else {
            reject(error);
          }
        },
      );
    });
  }
}

export async function rustTimeout<T>(
  duration: RustDuration,
  operation: Promise<T>,
): Promise<RustResult<T, Error>> {
  const milliseconds = Number(
    duration.seconds * 1000n +
      BigInt(Math.floor(duration.nanoseconds / 1_000_000)),
  );

  return await new Promise((resolve) => {
    const timer = setTimeout(() => {
      resolve(err(new Error("operation timed out")));
    }, milliseconds);

    operation.then(
      (value) => {
        clearTimeout(timer);
        resolve(ok(value));
      },
      (error) => {
        clearTimeout(timer);
        resolve(err(error));
      },
    );
  });
}

export async function acceptWebSocketWithConfig(
  socket: Socket,
  config: NodeWebSocketConfig,
): Promise<RustResult<NodeWebSocketStream, Error>> {
  try {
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
      return err(new Error("invalid HTTP request line"));
    }

    const headers = new Map<string, string>();

    for (const line of lines) {
      const colon = line.indexOf(":");

      if (colon <= 0) {
        return err(new Error("invalid HTTP header"));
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
      return err(new Error("invalid WebSocket upgrade request"));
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

    return ok(new NodeWebSocketStream(socket, config, reader));
  } catch (error) {
    return err(error);
  }
}
"#;
}
