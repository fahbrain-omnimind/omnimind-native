//! Integration tests for the OMNI3 codec framing guarantees.

use omnimind_ipc::{decode_frame_slice, encode_frame, FrameError, MAX_PAYLOAD};

#[test]
fn frame_layout_offsets() {
    let frame = encode_frame(b"abc");
    assert_eq!(&frame[..5], &[79, 77, 78, 73, 51]); // b"OMNI3"
    assert_eq!(frame[5], 1);
    assert_eq!(u32::from_be_bytes(frame[6..10].try_into().unwrap()), 3);
    assert_eq!(&frame[10..], b"abc");
}

#[test]
fn multi_frame_stream() {
    let mut stream = encode_frame(b"first");
    stream.extend(encode_frame(&[1u8, 2, 3]));
    let mut cursor = std::io::Cursor::new(stream);
    assert_eq!(omnimind_ipc::decode_frame(&mut cursor).unwrap(), b"first");
    assert_eq!(omnimind_ipc::decode_frame(&mut cursor).unwrap(), vec![1u8, 2, 3]);
}

#[test]
fn max_payload_boundary() {
    let payload = vec![7u8; MAX_PAYLOAD as usize];
    let frame = encode_frame(&payload);
    assert_eq!(decode_frame_slice(&frame).unwrap(), payload);
}

#[test]
fn version_zero_rejected() {
    let mut frame = encode_frame(b"x");
    frame[5] = 0;
    assert_eq!(
        decode_frame_slice(&frame).unwrap_err(),
        FrameError::UnsupportedVersion(0)
    );
}