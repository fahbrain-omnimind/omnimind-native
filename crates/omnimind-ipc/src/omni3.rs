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

use std::io::{self, Cursor, Read};

/// 5-byte ASCII magic identifying the frame family (`b"OMNI3"`).
pub const MAGIC: [u8; 5] = *b"OMNI3";
/// Current single-byte protocol version.
pub const VERSION: u8 = 1;
/// Total header size: 5 magic + 1 version + 4 length.
pub const HEADER_LEN: usize = 10;
/// Safety cap for a single frame (Python producer limits JSON to ~4 MB).
pub const MAX_PAYLOAD: u32 = 4 * 1024 * 1024;

/// Reasons a frame can be rejected or a stream can fail to yield one frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    /// Fewer than `HEADER_LEN` bytes before EOF.
    TruncatedHeader,
    /// Header parsed but fewer than `length` payload bytes were available.
    TruncatedPayload {
        /// Payload length declared in the header.
        expected: u32,
        /// Payload bytes actually available before EOF.
        got: u32,
    },
    /// First five bytes are not the OMNI3 magic.
    InvalidMagic([u8; 5]),
    /// Version byte is not the supported version.
    UnsupportedVersion(u8),
    /// Declared length exceeds `MAX_PAYLOAD` (rejected before allocating).
    LengthTooLarge(u32),
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FrameError::TruncatedHeader => write!(f, "frame shorter than {HEADER_LEN}-byte header"),
            FrameError::TruncatedPayload { expected, got } => {
                write!(f, "truncated payload: expected {expected} bytes, got {got}")
            }
            FrameError::InvalidMagic(m) => {
                write!(f, "bad magic: {:?}", String::from_utf8_lossy(m))
            }
            FrameError::UnsupportedVersion(v) => write!(f, "unsupported frame version {v}"),
            FrameError::LengthTooLarge(n) => {
                write!(f, "frame length {n} exceeds cap {MAX_PAYLOAD}")
            }
        }
    }
}

impl std::error::Error for FrameError {}

/// Result type for decode (error instead of Python's silent `None`).
pub type DecodeResult<T> = std::result::Result<T, FrameError>;

/// Build `magic | version | length BE | payload`.
pub fn encode_frame(payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).expect("payload fits u32");
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// Decode exactly one frame from `reader`. A clean EOF before any byte of the
/// header is reported as `TruncatedHeader` (strict; callers that want to
/// treat EOF at a frame boundary as "no more frames" should map it explicitly).
pub fn decode_frame<R: Read>(reader: &mut R) -> DecodeResult<Vec<u8>> {
    let mut header = [0u8; HEADER_LEN];
    let mut got = 0usize;
    while got < HEADER_LEN {
        match reader.read(&mut header[got..]) {
            Ok(0) => return Err(FrameError::TruncatedHeader),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(FrameError::TruncatedHeader),
        }
    }
    if header[0..5] != MAGIC[..] {
        return Err(FrameError::InvalidMagic(header[0..5].try_into().unwrap()));
    }
    let version = header[5];
    if version != VERSION {
        return Err(FrameError::UnsupportedVersion(version));
    }
    let length = u32::from_be_bytes(header[6..10].try_into().unwrap());
    if length > MAX_PAYLOAD {
        return Err(FrameError::LengthTooLarge(length));
    }
    let mut payload = vec![0u8; length as usize];
    let mut got = 0usize;
    while got < payload.len() {
        match reader.read(&mut payload[got..]) {
            Ok(0) => {
                return Err(FrameError::TruncatedPayload {
                    expected: length,
                    got: got as u32,
                })
            }
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => {
                return Err(FrameError::TruncatedPayload {
                    expected: length,
                    got: got as u32,
                })
            }
        }
    }
    Ok(payload)
}

/// Convenience: decode from a byte slice (one frame, trailing bytes ignored).
pub fn decode_frame_slice(bytes: &[u8]) -> DecodeResult<Vec<u8>> {
    decode_frame(&mut Cursor::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        for payload in [b"".as_slice(), b"{}", b"\x00\x01\x02", &[0u8; 5000]] {
            let frame = encode_frame(payload);
            assert_eq!(&frame[0..5], &MAGIC);
            assert_eq!(frame[5], VERSION);
            assert_eq!(
                u32::from_be_bytes(frame[6..10].try_into().unwrap()),
                payload.len() as u32
            );
            assert_eq!(frame.len(), HEADER_LEN + payload.len());
            assert_eq!(decode_frame_slice(&frame).unwrap(), payload);
        }
    }

    #[test]
    fn invalid_magic_rejected() {
        let mut frame = encode_frame(b"{}");
        frame[0..5].copy_from_slice(b"NOPE!");
        assert_eq!(
            decode_frame_slice(&frame).unwrap_err(),
            FrameError::InvalidMagic(*b"NOPE!")
        );
    }

    #[test]
    fn truncated_length_rejected() {
        let frame = encode_frame(b"0123456789");
        // header claims 9 bytes but only 3 payload bytes follow.
        let mut truncated = frame[..10 + 3].to_vec();
        truncated[6..10].copy_from_slice(&9u32.to_be_bytes());
        assert!(matches!(
            decode_frame_slice(&truncated).unwrap_err(),
            FrameError::TruncatedPayload { expected: 9, got: 3 }
        ));
        // header itself cut short
        assert!(matches!(
            decode_frame_slice(&frame[..5]).unwrap_err(),
            FrameError::TruncatedHeader
        ));
    }

    #[test]
    fn empty_payload_roundtrips() {
        let frame = encode_frame(b"");
        assert_eq!(frame.len(), HEADER_LEN);
        assert_eq!(u32::from_be_bytes(frame[6..10].try_into().unwrap()), 0);
        assert_eq!(decode_frame_slice(&frame).unwrap(), b"");
    }

    #[test]
    fn unsupported_version_rejected() {
        let mut frame = encode_frame(b"{}");
        frame[5] = 2;
        assert_eq!(
            decode_frame_slice(&frame).unwrap_err(),
            FrameError::UnsupportedVersion(2)
        );
    }

    #[test]
    fn oversized_length_rejected_before_reading_payload() {
        let frame = encode_frame(b"{}");
        let mut mutated = frame;
        mutated[6..10].copy_from_slice(&(MAX_PAYLOAD + 1).to_be_bytes());
        assert_eq!(
            decode_frame_slice(&mutated).unwrap_err(),
            FrameError::LengthTooLarge(MAX_PAYLOAD + 1)
        );
    }

    #[test]
    fn empty_stream_is_truncated_header() {
        assert!(matches!(
            decode_frame_slice(&[]).unwrap_err(),
            FrameError::TruncatedHeader
        ));
    }

    #[test]
    fn stream_reader_handles_partial_reads() {
        let frame = encode_frame(b"partial-reads");
        // Simulate a reader that only returns 3 bytes per call.
        let mut chunked = ChunkedReader::new(frame, 3);
        assert_eq!(decode_frame(&mut chunked).unwrap(), b"partial-reads");
    }

    struct ChunkedReader {
        data: Vec<u8>,
        pos: usize,
        max: usize,
    }
    impl ChunkedReader {
        fn new(data: Vec<u8>, max: usize) -> Self {
            Self { data, pos: 0, max }
        }
    }
    impl Read for ChunkedReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let n = buf.len().min(self.max).min(self.data.len() - self.pos);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }
}