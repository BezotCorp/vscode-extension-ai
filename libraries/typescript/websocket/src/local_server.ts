import { LocalServerConnection } from './local_server_connection';
import {
  acceptWebSocketWithConfig,
  NodeTcpListener,
  NodeWebSocketConfig,
  rustIpIsLoopback,
  rustSocketAddrIp,
  rustTimeout,
} from './node_runtime';
import type { RustResult } from './rust_runtime';
import { rustLen, rustMap, rustMapErr, rustToVec, rustTry, rustUnwrap, rustUnwrapOr } from './rust_runtime';
import type { RustSocketAddr } from './rust_types';
import type { TransportError } from './transport_error';
import type { TransportLimits } from './transport_limits';
export class LocalServer {
  private listener: NodeTcpListener;
  private limits: TransportLimits;

  private constructor(values: {
    listener: NodeTcpListener;
    limits: TransportLimits;
  }) {
    this.listener = values.listener;
    this.limits = values.limits;
  }

  public static async bind(limits: TransportLimits): Promise<RustResult<LocalServer, TransportError>> {
    const listener = rustTry(rustMapErr(await NodeTcpListener.bind(['127.0.0.1', 0]), (value) => ({ Bind: value })));
    return { Ok: new LocalServer({ listener: listener, limits: limits }) };
  }

  public address(): RustResult<RustSocketAddr, TransportError> {
    return rustMapErr(this.listener.localAddr(), (value) => ({ LocalAddress: value }));
  }

  public async accept(): Promise<RustResult<LocalServerConnection, TransportError>> {
    const [stream, peer_address] = rustTry(rustMapErr(await this.listener.accept(), (value) => ({ Accept: value })));
    if (!rustIpIsLoopback(rustSocketAddrIp(peer_address))) {
      return { Err: { NonLoopbackPeer: peer_address } };
    }
    const configuration = NodeWebSocketConfig.default()
      .maxMessageSize(this.limits.max_message_bytes)
      .maxFrameSize(this.limits.max_frame_bytes);
    const socket = rustTry(
      rustMapErr(
        rustTry(
          rustMapErr(
            await rustTimeout(this.limits.handshake_timeout, acceptWebSocketWithConfig(stream, configuration)),
            (_unused0: unknown) => 'HandshakeTimeout',
          ),
        ),
        (value) => ({ Handshake: value }),
      ),
    );
    return { Ok: LocalServerConnection.new(socket, this.limits) };
  }
}
