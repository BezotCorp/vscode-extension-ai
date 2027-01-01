import { createHash } from "node:crypto";
import {
  createServer,
  type Server,
  type Socket,
} from "node:net";

import type { RustResult } from "./rust_runtime.js";
import {
  rustSocketAddr,
  type RustDuration,
  type RustSocketAddr,
} from "./rust_types.js";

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
 * Buffers a socket permanently so no byte is lost between two reads. The socket
 * is paused while nothing is being read, so a peer cannot fill memory.
 */
class SocketReader {
  private buffer: Buffer = Buffer.alloc(0);
  private ended = false;
  private failure: Error | null = null;
  private wake: (() => void) | null = null;

  public constructor(private readonly socket: Socket) {
    socket.on("data", (chunk: Buffer) => {
      this.buffer = Buffer.concat([this.buffer, chunk]);

      if (this.wake === null) {
        socket.pause();
      }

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
    maximum: number,
  ): Promise<Buffer> {
    for (;;) {
      const index = this.buffer.indexOf(delimiter);
      const length = index < 0 ? this.buffer.length : index + delimiter.length;

      if (length > maximum) {
        throw new Error("WebSocket handshake is too large");
      }

      if (index >= 0) {
        const head = Buffer.from(
          this.buffer.subarray(0, index),
        );
        this.buffer = this.buffer.subarray(length);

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
      this.socket.resume();
    });

    if (this.failure !== null) {
      throw this.failure;
    }

    return true;
  }
}

type TcpConnection = [Socket, string, number];

/* Connections held while nobody accepts them, like a listen backlog. */
const MAX_PENDING_CONNECTIONS = 128;

class TcpListener {
  private readonly pending: TcpConnection[] = [];

  private readonly waiters: Array<{
    resolve: (connection: TcpConnection) => void;
    reject: (error: Error) => void;
  }> = [];

  private failure: Error | null = null;

  private constructor(private readonly server: Server) {
    this.server.on("connection", (socket) => {
      /* A reset before anyone reads must not take the process down. */
      socket.on("error", () => {});

      const host = socket.remoteAddress;
      const port = socket.remotePort;
      const waiter = this.waiters.shift();

      if (host === undefined || port === undefined) {
        socket.destroy();
        waiter?.reject(
          new Error("TCP peer address is unavailable"),
        );

        return;
      }

      const connection: TcpConnection = [socket, host, port];

      if (waiter === undefined) {
        if (this.pending.length >= MAX_PENDING_CONNECTIONS) {
          socket.destroy();

          return;
        }

        this.pending.push(connection);
      } else {
        waiter.resolve(connection);
      }
    });
  }

  public static async bind(
    address: { host: string; port: number },
  ): Promise<TcpListener> {
    const server = createServer();
    const listener = new TcpListener(server);

    return await new Promise((resolve, reject) => {
      server.once("error", reject);

      server.listen(address, () => {
        server.removeListener("error", reject);
        server.on("error", (error) => listener.fail(error));
        resolve(listener);
      });
    });
  }

  public localAddr(): { host: string; port: number } {
    const address = this.server.address();

    if (address === null || typeof address === "string") {
      throw new Error("TCP listener has no IP socket address");
    }

    return { host: address.address, port: address.port };
  }

  public async accept(): Promise<TcpConnection> {
    const pending = this.pending.shift();

    if (pending !== undefined) {
      return pending;
    }

    if (this.failure !== null) {
      throw this.failure;
    }

    return await new Promise((resolve, reject) => {
      this.waiters.push({ resolve, reject });
    });
  }

  private fail(error: Error): void {
    this.failure = error;

    for (const waiter of this.waiters.splice(0)) {
      waiter.reject(error);
    }
  }
}

type NodeConnection = [Socket, RustSocketAddr];

export class NodeTcpListener {
  private constructor(private readonly listener: TcpListener) {}

  public static async bind(
    address: RustSocketAddr | readonly [string, number | bigint],
  ): Promise<RustResult<NodeTcpListener, Error>> {
    try {
      const parsed =
        typeof address === "string"
          ? parseSocketAddress(address)
          : { host: address[0], port: Number(address[1]) };

      return ok(new NodeTcpListener(await TcpListener.bind(parsed)));
    } catch (error) {
      return err(error);
    }
  }

  public localAddr(): RustResult<RustSocketAddr, Error> {
    try {
      const address = this.listener.localAddr();

      return ok(socketAddress(address.host, address.port));
    } catch (error) {
      return err(error);
    }
  }

  public async accept(): Promise<RustResult<NodeConnection, Error>> {
    try {
      const [socket, host, port] = await this.listener.accept();

      return ok([socket, socketAddress(host, port)]);
    } catch (error) {
      return err(error);
    }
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

const CLOSE_GRACE_MILLISECONDS = 5_000;

class WebSocketProtocolError extends Error {
  public constructor(
    public readonly closeCode: number,
    message: string,
  ) {
    super(message);
  }
}

type WebSocketFrame = {
  fin: boolean;
  opcode: number;
  payload: Buffer;
};

/* RFC 6455 framing for the server side of one connection. */
class WebSocketTransport {
  private fragments: Buffer[] = [];
  private fragmentedOpcode: number | null = null;
  private fragmentedLength = 0n;
  private closeSent = false;
  private finished = false;

  public constructor(
    private readonly socket: Socket,
    private readonly reader: SocketReader,
    private readonly maxFrameSize: () => bigint | null,
    private readonly maxMessageSize: () => bigint | null,
  ) {}

  /* A whole message or control frame; null once the connection is over. */
  public async readMessage(): Promise<{
    opcode: number;
    payload: Buffer;
  } | null> {
    if (this.finished) {
      return null;
    }

    try {
      for (;;) {
        const frame = await this.readFrame();

        if (frame.opcode === 0x8) {
          await this.answerClose(frame.payload);

          return frame;
        }

        if (frame.opcode >= 0x8) {
          return frame;
        }

        const message = this.assemble(frame);

        if (message !== null) {
          return message;
        }
      }
    } catch (error) {
      await this.abort(error);

      throw error;
    }
  }

  public async writeMessage(
    opcode: number,
    payload: Buffer,
  ): Promise<void> {
    if (this.closeSent || this.finished) {
      throw new Error("WebSocket connection is closed");
    }

    if (opcode >= 0x8 && payload.length > 125) {
      throw new Error("WebSocket control payload is too large");
    }

    if (opcode === 0x8) {
      this.closeSent = true;
    }

    await this.writeFrame(opcode, payload);

    if (opcode === 0x8) {
      this.release();
    }
  }

  /* Closing an already closed connection is not an error. */
  public async close(payload: Buffer): Promise<void> {
    if (!this.closeSent && !this.finished) {
      await this.writeMessage(0x8, payload);
    }
  }

  private async answerClose(payload: Buffer): Promise<void> {
    if (payload.length === 1) {
      throw new WebSocketProtocolError(1002, "invalid WebSocket close frame");
    }

    if (payload.length >= 2) {
      const code = payload.readUInt16BE(0);

      if (
        !(
          (code >= 1000 && code <= 1003) ||
          (code >= 1007 && code <= 1014) ||
          (code >= 3000 && code <= 4999)
        )
      ) {
        throw new WebSocketProtocolError(1002, "invalid WebSocket close code");
      }

      this.decodeText(payload.subarray(2));
    }

    try {
      await this.close(Buffer.from(payload.subarray(0, 2)));
    } catch {
      /* The peer may already have dropped the connection. */
    }

    this.finished = true;
  }

  private assemble(frame: WebSocketFrame): {
    opcode: number;
    payload: Buffer;
  } | null {
    if ((frame.opcode === 0x0) !== (this.fragmentedOpcode !== null)) {
      throw new WebSocketProtocolError(1002, "unexpected WebSocket continuation");
    }

    const opcode = this.fragmentedOpcode ?? frame.opcode;

    if (!frame.fin) {
      this.fragmentedOpcode = opcode;
      this.fragmentedLength += BigInt(frame.payload.length);

      if (frame.payload.length > 0) {
        this.fragments.push(frame.payload);
      }

      return null;
    }

    const payload = this.fragments.length === 0
      ? frame.payload
      : Buffer.concat([...this.fragments, frame.payload]);

    this.fragments = [];
    this.fragmentedOpcode = null;
    this.fragmentedLength = 0n;

    if (opcode === 0x1) {
      this.decodeText(payload);
    }

    return { opcode, payload };
  }

  private decodeText(payload: Buffer): void {
    try {
      new TextDecoder("utf-8", { fatal: true }).decode(payload);
    } catch {
      throw new WebSocketProtocolError(1007, "invalid UTF-8 in WebSocket text");
    }
  }

  private async readFrame(): Promise<WebSocketFrame> {
    const header = await this.require(2, "frame header");
    const fin = (header[0] & 0x80) !== 0;
    const opcode = header[0] & 0x0f;
    const masked = (header[1] & 0x80) !== 0;
    let length = BigInt(header[1] & 0x7f);

    if ((header[0] & 0x70) !== 0) {
      throw new WebSocketProtocolError(1002, "reserved WebSocket bits are set");
    }

    if (![0x0, 0x1, 0x2, 0x8, 0x9, 0xa].includes(opcode)) {
      throw new WebSocketProtocolError(1002, "reserved WebSocket opcode");
    }

    if (opcode >= 0x8 && (!fin || length > 125n)) {
      throw new WebSocketProtocolError(1002, "invalid WebSocket control frame");
    }

    if (length === 126n) {
      const extended = await this.require(2, "frame length");
      length = BigInt(extended.readUInt16BE(0));
    } else if (length === 127n) {
      const extended = await this.require(8, "frame length");
      length = extended.readBigUInt64BE(0);
    }

    if (opcode < 0x8) {
      this.ensureSize(length, this.maxFrameSize());
      this.ensureSize(this.fragmentedLength + length, this.maxMessageSize());
    }

    if (length > BigInt(Number.MAX_SAFE_INTEGER)) {
      throw new WebSocketProtocolError(1009, "WebSocket frame is too large");
    }

    if (!masked) {
      throw new WebSocketProtocolError(1002, "client WebSocket frames must be masked");
    }

    const mask = await this.require(4, "frame mask");
    const payload = await this.require(
      Number(length),
      "frame payload",
    );

    for (let index = 0; index < payload.length; index += 1) {
      payload[index] ^= mask[index % 4];
    }

    return { fin, opcode, payload };
  }

  private ensureSize(actual: bigint, maximum: bigint | null): void {
    if (maximum !== null && actual > maximum) {
      throw new WebSocketProtocolError(
        1009,
        "WebSocket message exceeds configured maximum",
      );
    }
  }

  /* Tells the peer why, when the protocol has a code for it, then lets go. */
  private async abort(error: unknown): Promise<void> {
    this.fragments = [];

    if (error instanceof WebSocketProtocolError && !this.closeSent) {
      const code = Buffer.alloc(2);
      code.writeUInt16BE(error.closeCode, 0);

      try {
        this.closeSent = true;
        await this.writeFrame(0x8, code);
      } catch {
        /* The original failure is the one to report. */
      }
    }

    this.finished = true;
    this.release();
  }

  /* A peer that never finishes closing must not keep the socket. */
  private release(): void {
    this.socket.end();
    setTimeout(() => this.socket.destroy(), CLOSE_GRACE_MILLISECONDS).unref();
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

export class NodeWebSocketStream {
  private readonly transport: WebSocketTransport;

  public constructor(
    socket: Socket,
    config: NodeWebSocketConfig,
    reader: SocketReader,
  ) {
    this.transport = new WebSocketTransport(
      socket,
      reader,
      () => config.max_frame_size,
      () => config.max_message_size,
    );
  }

  public async next(): Promise<
    RustResult<NodeWebSocketMessage | null, Error>
  > {
    try {
      const frame = await this.transport.readMessage();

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
        await this.transport.writeMessage(0x1, Buffer.from(message.Text, "utf8"));
      } else if ("Binary" in message) {
        await this.transport.writeMessage(0x2, Buffer.from(message.Binary));
      } else if ("Ping" in message) {
        await this.transport.writeMessage(0x9, Buffer.from(message.Ping));
      } else if ("Pong" in message) {
        await this.transport.writeMessage(0xa, Buffer.from(message.Pong));
      } else if ("Close" in message) {
        await this.transport.writeMessage(
          0x8,
          message.Close === null
            ? Buffer.alloc(0)
            : Buffer.from(message.Close),
        );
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
    try {
      await this.transport.close(Buffer.alloc(0));

      return ok(null);
    } catch (error) {
      return err(error);
    }
  }
}

/*
 * A promise cannot be cancelled in general. An operation that owns a resource
 * registers how to release it when its time runs out.
 */
const cancellations = new WeakMap<Promise<unknown>, () => void>();

function cancellableOperation<T>(
  operation: Promise<T>,
  cancel: () => void,
): Promise<T> {
  cancellations.set(operation, cancel);

  return operation;
}

/* The longest delay a JavaScript timer can hold. */
const MAX_TIMER_MILLISECONDS = 2_147_483_647;

async function withTimeout<T>(
  milliseconds: number,
  operation: Promise<T>,
): Promise<T> {
  return await new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      cancellations.get(operation)?.();
      reject(new Error("operation timed out"));
    }, Math.min(milliseconds, MAX_TIMER_MILLISECONDS));

    operation.then(
      (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      (error) => {
        clearTimeout(timer);
        reject(error);
      },
    );
  });
}

export async function rustTimeout<T>(
  duration: RustDuration,
  operation: Promise<T>,
): Promise<RustResult<T, Error>> {
  const milliseconds = Number(
    duration.seconds * 1000n +
      BigInt(Math.floor(duration.nanoseconds / 1_000_000)),
  );

  try {
    return ok(await withTimeout(milliseconds, operation));
  } catch (error) {
    return err(error);
  }
}

const MAX_HANDSHAKE_BYTES = 65_536;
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

async function upgradeWebSocket(
  socket: Socket,
  config: NodeWebSocketConfig,
): Promise<RustResult<NodeWebSocketStream, Error>> {
  try {
    const reader = await acceptWebSocket(socket);

    return ok(new NodeWebSocketStream(socket, config, reader));
  } catch (error) {
    socket.destroy();

    return err(error);
  }
}

/* A handshake abandoned by a timeout closes its socket. */
export function acceptWebSocketWithConfig(
  socket: Socket,
  config: NodeWebSocketConfig,
): Promise<RustResult<NodeWebSocketStream, Error>> {
  return cancellableOperation(
    upgradeWebSocket(socket, config),
    () => socket.destroy(),
  );
}
