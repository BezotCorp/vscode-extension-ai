import type { Usize, RustDuration } from "./rust_types.js";
export type TransportLimits = { max_message_bytes: Usize; max_frame_bytes: Usize; handshake_timeout: RustDuration };
