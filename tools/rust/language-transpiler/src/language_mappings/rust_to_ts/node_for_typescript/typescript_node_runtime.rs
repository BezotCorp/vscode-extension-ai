use crate::ecosystem_ecmascript::{
    BinaryData, NodeWebSocketDeclarations, SocketAddress, SocketReader, TcpListener, Timeout,
    WebSocketHandshake, WebSocketTransport,
};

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

    pub(crate) fn content() -> String {
        [
            r#"import { createHash } from "node:crypto";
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

"#,
            BinaryData::CONTENT,
            r#"function ok<T>(value: T): RustResult<T, Error> {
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

"#,
            SocketAddress::CONTENT,
            r#"function socketAddress(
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

"#,
            SocketReader::CONTENT,
            r#""#,
            TcpListener::CONTENT,
            r#"type NodeConnection = [Socket, RustSocketAddr];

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

"#,
            NodeWebSocketDeclarations::CONTENT,
            r#""#,
            WebSocketTransport::CONTENT,
            r#"export class NodeWebSocketStream {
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

"#,
            Timeout::CONTENT,
            r#"export async function rustTimeout<T>(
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

"#,
            WebSocketHandshake::CONTENT,
            r#"async function upgradeWebSocket(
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
"#,
        ]
        .concat()
    }
}
