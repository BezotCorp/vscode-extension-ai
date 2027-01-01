import type { RustResult } from "./rust_runtime.js";
import type { RustSocketAddr } from "./rust_types.js";
import { LocalServerConnection } from "./local_server_connection.js";
import { NodeTcpListener, NodeWebSocketConfig, acceptWebSocketWithConfig, rustIpIsLoopback, rustSocketAddrIp, rustTimeout } from "./node_runtime.js";
import { RustResultBoundary, rustMapErr } from "./rust_runtime.js";
import { TransportError } from "./transport_error.js";
import { TransportLimits } from "./transport_limits.js";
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
    const __rust_result = new RustResultBoundary<TransportError>();
    try {
      let listener = __rust_result.take(rustMapErr(await NodeTcpListener.bind(["127.0.0.1", 0]), (value) => ({ Bind: value })));
      return { Ok: new LocalServer({ listener: listener, limits: { ...limits } }) };
    } catch (error) {
      return __rust_result.recover(error);
    }
  }

  public address(): RustResult<RustSocketAddr, TransportError> {
    return rustMapErr(this.listener.localAddr(), (value) => ({ LocalAddress: value }));
  }

  public async accept(): Promise<RustResult<LocalServerConnection, TransportError>> {
    const __rust_result = new RustResultBoundary<TransportError>();
    try {
      let [stream, peer_address] = __rust_result.take(rustMapErr(await this.listener.accept(), (value) => ({ Accept: value })));
      if (!rustIpIsLoopback(rustSocketAddrIp(peer_address))) {
        return { Err: { NonLoopbackPeer: peer_address } };
      }
      let configuration = NodeWebSocketConfig.default().maxMessageSize(this.limits.max_message_bytes).maxFrameSize(this.limits.max_frame_bytes);
      let socket = __rust_result.take(rustMapErr(__rust_result.take(rustMapErr(await rustTimeout(this.limits.handshake_timeout, acceptWebSocketWithConfig(stream, configuration)), (__rust_unused) => ("HandshakeTimeout"))), (value) => ({ Handshake: value })));
      return { Ok: LocalServerConnection.new(socket, { ...this.limits }) };
    } catch (error) {
      return __rust_result.recover(error);
    }
  }

}
