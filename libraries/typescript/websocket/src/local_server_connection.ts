import { bytesFrom, type NodeWebSocketStream, utf8BytesFrom } from './node_runtime';
import type { RustResult } from './rust_runtime';
import { rustLen, rustMap, rustMapErr, rustToVec, rustTry, rustUnwrap, rustUnwrapOr } from './rust_runtime';
import type { U8, Usize } from './rust_types';
import type { TransportError } from './transport_error';
import type { TransportLimits } from './transport_limits';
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

  public static new(socket: NodeWebSocketStream, limits: TransportLimits): LocalServerConnection {
    return new LocalServerConnection({ socket: socket, limits: limits });
  }

  public async receive(): Promise<RustResult<Array<U8> | null, TransportError>> {
    while (true) {
      const __rust_let_else_0 = await this.socket.next();
      if (__rust_let_else_0 === null) {
        return { Ok: null };
      }
      const message = __rust_let_else_0;
      const __rust_match_1 = rustTry(rustMapErr(message, (value) => ({ Receive: value })));
      if (typeof __rust_match_1 === 'object' && __rust_match_1 !== null && 'Text' in __rust_match_1) {
        const payload = __rust_match_1.Text;
        return { Ok: rustToVec(new TextEncoder().encode(payload)) };
      } else if (typeof __rust_match_1 === 'object' && __rust_match_1 !== null && 'Binary' in __rust_match_1) {
        const payload = __rust_match_1.Binary;
        return { Ok: rustToVec(payload) };
      } else if (typeof __rust_match_1 === 'object' && __rust_match_1 !== null && 'Ping' in __rust_match_1) {
        const payload = __rust_match_1.Ping;
        rustTry(rustMapErr(await this.socket.send({ Pong: payload }), (value) => ({ Send: value })));
      } else if (typeof __rust_match_1 === 'object' && __rust_match_1 !== null && 'Pong' in __rust_match_1) {
      } else if (typeof __rust_match_1 === 'object' && __rust_match_1 !== null && 'Close' in __rust_match_1) {
        return { Ok: null };
      } else if (typeof __rust_match_1 === 'object' && __rust_match_1 !== null && 'Frame' in __rust_match_1) {
        return { Err: 'UnsupportedMessage' };
      }
    }
  }

  public async sendText(payload: string): Promise<RustResult<null, TransportError>> {
    rustTry(this.ensureOutgoingSize(rustLen(payload)));
    return rustMapErr(await this.socket.send({ Text: utf8BytesFrom(payload) }), (value) => ({ Send: value }));
  }

  public async sendBinary(payload: Array<U8>): Promise<RustResult<null, TransportError>> {
    rustTry(this.ensureOutgoingSize(rustLen(payload)));
    return rustMapErr(await this.socket.send({ Binary: bytesFrom(payload) }), (value) => ({ Send: value }));
  }

  public async close(): Promise<RustResult<null, TransportError>> {
    return rustMapErr(await this.socket.close(null), (value) => ({ Send: value }));
  }

  private ensureOutgoingSize(actual: Usize): RustResult<null, TransportError> {
    if (actual <= this.limits.max_message_bytes) {
      return { Ok: null };
    }
    return { Err: { MessageTooLarge: { actual: actual, maximum: this.limits.max_message_bytes } } };
  }
}
