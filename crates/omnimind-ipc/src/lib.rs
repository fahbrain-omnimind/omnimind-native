//! OMNI3 frame codec — port of
//! `src/infrastructure/integration_loop_state_publisher.py`.
//!
//! Wire format (big-endian):
//!
//! ```text
//! offset  size  field
//! 0       5     magic  "OMNI3"
//! 5       1     version u8 = 1
//! 6       4     length u32 BE = payload length (bytes)
//! 10      N     payload (opaque bytes; JSON in the Python producer)
//! ```
//!
//! `encode_frame` produces the full frame; `decode_frame` consumes exactly
//! one frame from a reader (slice, Cursor, or any `Read`) and reports
//! truncated input, wrong magic/version or malformed length via `FrameError`.
//!
//! Server socket handling (accept loop, threading, heartbeat, push-on-connect)
//! is explicitly out of scope.

#![deny(missing_docs)]

pub mod omni3;
pub use omni3::*;