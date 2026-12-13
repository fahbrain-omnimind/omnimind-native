//! Integration tests for the OMNI3 Unix socket transport.
//!
//! Every test uses a `tempdir` socket path: bind the server, run a roundtrip
//! through real Unix sockets, and cover rejection of a bad magic / oversized
//! length frame.

use std::io::{Read, Write};
use std::sync::Arc;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

use omnimind_ipc::socket::{
    Omni3FrameIo, Omni3SocketClient, Omni3SocketServer, SocketError, DEFAULT_TIMEOUT,
};
use omnimind_ipc::{decode_frame_slice, encode_frame, FrameError};

fn temp_socket_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

fn socket_path(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("omni3.sock")
}

#[test]
fn server_bind_send_recv_roundtrip() {
    let dir = temp_socket_dir();
    let path = socket_path(&dir);

    let mut server = Omni3SocketServer::bind(&path).expect("bind");
    let payload = br#"{"state":"running","cycle":42}"#;
    server.publish(payload);

    let server_handle = std::thread::spawn(move || {
        let mut server = server;
        server
            .serve_once(Duration::from_secs(5))
            .expect("serve_once");
    });

    let mut client = Omni3SocketClient::connect_default(&path).expect("connect");
    // Push-on-connect: the server replies before any request frame.
    let reply = client.recv().expect("recv reply");
    assert_eq!(reply, payload);

    server_handle.join().expect("server thread");
}

#[test]
fn server_receives_client_frame_then_replies() {
    let dir = temp_socket_dir();
    let path = socket_path(&dir);

    let mut server = Omni3SocketServer::bind(&path).expect("bind");
    server.publish(b"state-v2");

    let server_handle = std::thread::spawn(move || {
        let mut server = server;
        server
            .serve_once(Duration::from_secs(5))
            .expect("serve_once");
    });

    let mut client = Omni3SocketClient::connect_default(&path).expect("connect");
    client.send(b"{\"cmd\":\"get_state\"}").expect("send request");
    let reply = client.recv().expect("recv reply");
    assert_eq!(reply, b"state-v2");

    server_handle.join().expect("server thread");
}

#[test]
fn client_roundtrip_matches_payload() {
    let dir = temp_socket_dir();
    let path = socket_path(&dir);

    let mut server = Omni3SocketServer::bind(&path).expect("bind");
    server.publish(b"hello-omni3");

    let server_handle = std::thread::spawn(move || {
        let mut server = server;
        server
            .serve_once(Duration::from_secs(5))
            .expect("serve_once");
    });

    let mut client = Omni3SocketClient::connect_default(&path).expect("connect");
    let reply = client.roundtrip(b"ping").expect("roundtrip");
    assert_eq!(reply, b"hello-omni3");

    server_handle.join().expect("server thread");
}

#[test]
fn frame_io_roundtrip_on_raw_stream() {
    let dir = temp_socket_dir();
    let path = socket_path(&dir);
    let listener = UnixListener::bind(&path).expect("bind raw listener");

    let server_handle = std::thread::spawn(move || {
        let (stream, _peer) = listener.accept().expect("accept");
        let mut io = Omni3FrameIo::new(stream);
        let received = io.recv_frame().expect("server recv");
        assert_eq!(received, b"request-payload");
        io.send_frame(b"response-payload").expect("server send");
    });

    let mut client = UnixStream::connect(&path).expect("connect raw");
    client
        .write_all(&encode_frame(b"request-payload"))
        .expect("write request");

    let mut buf = Vec::new();
    client.read_to_end(&mut buf).expect("read reply");
    let reply = decode_frame_slice(&buf).expect("decode reply");
    assert_eq!(reply, b"response-payload");

    server_handle.join().expect("server thread");
}

#[test]
fn rejects_invalid_magic_over_socket() {
    let dir = temp_socket_dir();
    let path = socket_path(&dir);
    let listener = UnixListener::bind(&path).expect("bind raw listener");

    // Raw client sends a frame with a corrupted magic; the server decodes it
    // and must surface FrameError::InvalidMagic.
    let server_handle = std::thread::spawn(move || {
        let (stream, _peer) = listener.accept().expect("accept");
        let mut io = Omni3FrameIo::new(stream);
        let result = io.recv_frame();
        // The server replies with an error frame-less close; the important
        // part is the error variant from decoding the corrupted magic.
        result
    });

    let mut client = UnixStream::connect(&path).expect("connect raw");
    let mut bad = encode_frame(b"payload");
    bad[0..5].copy_from_slice(b"NOPE!");
    client.write_all(&bad).expect("write bad frame");
    client.shutdown(std::net::Shutdown::Write).expect("shutdown write");

    let received = server_handle.join().expect("server thread");
    assert!(matches!(received.unwrap_err(), SocketError::Frame(FrameError::InvalidMagic(m)) if m == *b"NOPE!"));
}

#[test]
fn rejects_oversized_length_over_socket() {
    let dir = temp_socket_dir();
    let path = socket_path(&dir);
    let listener = UnixListener::bind(&path).expect("bind raw listener");

    let server_handle = std::thread::spawn(move || {
        let (stream, _peer) = listener.accept().expect("accept");
        let mut io = Omni3FrameIo::new(stream);
        io.recv_frame()
    });

    let mut client = UnixStream::connect(&path).expect("connect raw");
    let mut frame = encode_frame(b"x");
    frame[6..10].copy_from_slice(&(u32::MAX).to_be_bytes());
    client.write_all(&frame).expect("write oversized header");

    let received = server_handle.join().expect("server thread");
    assert!(matches!(received.unwrap_err(), SocketError::Frame(FrameError::LengthTooLarge(n)) if n == u32::MAX));
}

#[test]
fn client_rejects_connection_refused() {
    let dir = temp_socket_dir();
    let path = socket_path(&dir);
    // Nothing listening: connect must fail with an I/O error.
    let err = Omni3SocketClient::connect_default(&path).unwrap_err();
    assert!(matches!(err, SocketError::Io(_)));
}

#[test]
fn default_timeout_is_five_seconds() {
    assert_eq!(DEFAULT_TIMEOUT, Duration::from_secs(5));
}

#[test]
fn server_drop_removes_socket_file() {
    let dir = temp_socket_dir();
    let path = socket_path(&dir);
    {
        let server = Omni3SocketServer::bind(&path).expect("bind");
        assert!(path.exists());
        assert_eq!(server.published(), b"");
    }
    assert!(!path.exists(), "socket file removed on drop");
}

#[test]
fn serve_forever_answers_connections() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let dir = temp_socket_dir();
    let path = socket_path(&dir);

    let mut server = Omni3SocketServer::bind(&path).expect("bind");
    server.publish(b"live-state");

    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let runner = std::thread::spawn(move || {
        let _ = server.serve_forever(move || flag.load(Ordering::SeqCst));
    });

    // Wait for the loop to be accepting before connecting.
    for _ in 0..100 {
        if Omni3SocketClient::connect_default(&path).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    let mut client = Omni3SocketClient::connect_default(&path).expect("connect");
    let reply = client.roundtrip(b"first").expect("first roundtrip");
    assert_eq!(reply, b"live-state");

    // A second connection on a fresh stream is answered by the loop too
    // (push-on-connect, no request frame consumed).
    let mut client2 = Omni3SocketClient::connect_default(&path).expect("connect2");
    let reply = client2.roundtrip(b"second").expect("second roundtrip");
    assert_eq!(reply, b"live-state");

    // A third connection proves the loop keeps serving after a reply.
    let mut client3 = Omni3SocketClient::connect_default(&path).expect("connect3");
    let reply = client3.roundtrip(b"third").expect("third roundtrip");
    assert_eq!(reply, b"live-state");

    stop.store(true, Ordering::SeqCst);
    // Wait for the detached loop to observe the stop predicate and remove
    // the socket file; the accept blocks until a connection arrives, so
    // open one to wake it.
    let waker = Omni3SocketClient::connect_default(&path);
    if let Ok(mut w) = waker {
        let _ = w.roundtrip(b"wake");
    }
    let mut removed = false;
    for _ in 0..400 {
        if !path.exists() {
            removed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(removed, "socket file removed when the server loop stops");
}
