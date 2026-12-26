import type { RustSocketAddr, Usize } from './rust_types';
export type TransportError =
  | { Bind: Error }
  | { LocalAddress: Error }
  | { Accept: Error }
  | { NonLoopbackPeer: RustSocketAddr }
  | 'HandshakeTimeout'
  | { Handshake: Error }
  | { Receive: Error }
  | { Send: Error }
  | { MessageTooLarge: { actual: Usize; maximum: Usize } }
  | 'UnsupportedMessage';
