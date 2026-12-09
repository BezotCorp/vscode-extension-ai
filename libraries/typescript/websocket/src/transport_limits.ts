import type { RustDuration, Usize } from './rust_types';
export type TransportLimits = { max_message_bytes: Usize; max_frame_bytes: Usize; handshake_timeout: RustDuration };
