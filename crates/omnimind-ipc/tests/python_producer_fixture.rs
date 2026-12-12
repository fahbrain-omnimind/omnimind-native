//! Fixture produced by the Python producer:
//! `b"OMNI3" + struct.pack(">BI", 1, len(payload)) + payload`.
//!
//! This pins the real wire format (5-byte magic, 10-byte header), not the
//! earlier 4-byte/9-byte draft.

use omnimind_ipc::{decode_frame_slice, encode_frame};

#[test]
fn python_frame_bytes_are_exact() {
    let frame = encode_frame(b"abc");
    let expected: Vec<u8> = vec![
        0x4f, 0x4d, 0x4e, 0x49, 0x33, // b"OMNI3"
        0x01, // version
        0x00, 0x00, 0x00, 0x03, // length BE
        b'a', b'b', b'c',
    ];
    assert_eq!(frame, expected);
    assert_eq!(decode_frame_slice(&expected).unwrap(), b"abc");
}

#[test]
fn empty_python_frame_is_ten_bytes() {
    let frame = encode_frame(b"");
    assert_eq!(
        frame,
        vec![0x4f, 0x4d, 0x4e, 0x49, 0x33, 0x01, 0x00, 0x00, 0x00, 0x00]
    );
}
