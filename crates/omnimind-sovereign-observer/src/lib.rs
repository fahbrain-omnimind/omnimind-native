//! Read-only slice 0/1 for `sovereign_daemon`.
//!
//! No sockets, no writes, no command execution. The frame codec and the pure
//! state/sensor functions are hermetic and test against fixtures.

pub mod frame;
pub mod sensors;
pub mod state;

pub use frame::{decode_frame, encode_frame, Frame, FrameError, MAX_PAYLOAD};
pub use sensors::{canonical_pressure, PressureInput, PressureLevel};
pub use state::{build_state, StateInput, StateOutput};
