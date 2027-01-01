import type { RustResult } from "./rust_runtime.js";
import type { U8, Usize } from "./rust_types.js";
import { NodeWebSocketStream, bytesFrom, utf8BytesFrom } from "./node_runtime.js";
import { RustResultBoundary, rustLen, rustMapErr, rustToVec } from "./rust_runtime.js";
import { TransportError } from "./transport_error.js";
import { TransportLimits } from "./transport_limits.js";
import { usize } from "./rust_types.js";
export class LocalServerConnection {
  private socket: NodeWebSocketStream;
  private limits: TransportLimits;

  private constructor(values: {
    socket: NodeWebSocketStream;
    limits: TransportLimits;
  }) {
    this.socket = values.socket;
    this.limits = values.limits;
  }

  /** @internal */
  public static new(socket: NodeWebSocketStream, limits: TransportLimits): LocalServerConnection {
    return new LocalServerConnection({ socket: socket, limits: { ...limits } });
  }

  public async receive(): Promise<RustResult<Array<U8> | null, TransportError>> {
    const __rust_result = new RustResultBoundary<TransportError>();
    try {
      while (true) {
        const __rust_let_else = await this.socket.next();
        if (!(__rust_let_else !== null)) {
          return { Ok: null };
        }
        const message = __rust_let_else;
        const __rust_match = __rust_result.take(rustMapErr(message, (value) => ({ Receive: value })));
        if (typeof __rust_match === "object" && __rust_match !== null && "Text" in __rust_match) {
          const payload = __rust_match.Text;
          return { Ok: rustToVec(new TextEncoder().encode(payload)) };
        }
        else if (typeof __rust_match === "object" && __rust_match !== null && "Binary" in __rust_match) {
          const payload_1 = __rust_match.Binary;
          return { Ok: rustToVec(payload_1) };
        }
        else if (typeof __rust_match === "object" && __rust_match !== null && "Ping" in __rust_match) {
          const payload_2 = __rust_match.Ping;
          __rust_result.take(rustMapErr(await this.socket.send({ Pong: payload_2 }), (value) => ({ Send: value })));
        }
        else if (typeof __rust_match === "object" && __rust_match !== null && "Pong" in __rust_match) {
        }
        else if (typeof __rust_match === "object" && __rust_match !== null && "Close" in __rust_match) {
          let __rust_unused = await this.socket.next();
          return { Ok: null };
        }
        else if (typeof __rust_match === "object" && __rust_match !== null && "Frame" in __rust_match) {
          return { Err: "UnsupportedMessage" };
        }
        else { throw new globalThis.Error("non-exhaustive Rust match"); }
      }
    } catch (error) {
      return __rust_result.recover(error);
    }
  }

  public async send_text(payload: string): Promise<RustResult<null, TransportError>> {
    const __rust_result = new RustResultBoundary<TransportError>();
    try {
      __rust_result.take(this.ensure_outgoing_size(rustLen(payload)));
      return rustMapErr(await this.socket.send({ Text: utf8BytesFrom(payload) }), (value) => ({ Send: value }));
    } catch (error) {
      return __rust_result.recover(error);
    }
  }

  public async send_binary(payload: Array<U8>): Promise<RustResult<null, TransportError>> {
    const __rust_result = new RustResultBoundary<TransportError>();
    try {
      __rust_result.take(this.ensure_outgoing_size(rustLen(payload)));
      return rustMapErr(await this.socket.send({ Binary: bytesFrom(payload) }), (value) => ({ Send: value }));
    } catch (error) {
      return __rust_result.recover(error);
    }
  }

  public async close(): Promise<RustResult<null, TransportError>> {
    return rustMapErr(await this.socket.close(null), (value) => ({ Send: value }));
  }

  private ensure_outgoing_size(actual: Usize): RustResult<null, TransportError> {
    if ((usize.compare(actual, this.limits.max_message_bytes) <= 0)) {
      return { Ok: null };
    }
    return { Err: { MessageTooLarge: { actual: actual, maximum: this.limits.max_message_bytes } } };
  }

}
