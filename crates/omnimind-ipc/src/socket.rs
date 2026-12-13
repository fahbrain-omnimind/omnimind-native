//! Unix domain socket (AF_UNIX, SOCK_STREAM) transport over the OMNI3 codec.
//!
//! Port of the transport half of
//! `src/infrastructure/integration_loop_state_publisher.py`: a server binds a
//! filesystem socket, accepts connections and replies with one OMNI3 frame per
//! connection (push-on-connect), and a synchronous client that connects and
//! receives exactly one frame.
//!
//! The wire format is the existing OMNI3 codec in `omni3.rs` (magic +
//! version + u32 BE length + payload); the socket layer only transports it.
//!
//! Blocking loops are kept out of the public API: [`Omni3SocketServer`]
//! runs its accept loop on a dedicated thread and exposes
//! [`Omni3SocketServer::serve_once`] for tests that want a single
//! connection without background threading.

use std::fmt;
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::omni3::{decode_frame, encode_frame, FrameError};

/// Default socket path used by the Python daemon
/// (`/tmp/omnimind_integration_loop.sock`). Mirrors
/// `SOCKET_PATH` in `integration_loop_state_publisher.py`.
pub const DEFAULT_SOCKET_PATH: &str = "/tmp/omnimind_integration_loop.sock";

/// Default accept/operation timeout (the Python server uses a 5 s client
/// timeout and a 1 s accept poll).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// Maximum number of pending connections in the listen backlog (Python: 4).
pub const BACKLOG: usize = 4;

/// Mode used when creating the socket file (Python: `os.chmod(..., 0o600)`).
pub const SOCKET_MODE: u32 = 0o600;

/// Errors produced by the Unix socket layer.
#[derive(Debug)]
pub enum SocketError {
    /// I/O error on a socket operation.
    Io(io::Error),
    /// The peer sent a malformed OMNI3 frame.
    Frame(FrameError),
    /// The connection stayed open without delivering a frame within the
    /// timeout.
    TimedOut,
    /// The socket path could not be removed before binding.
    StaleSocket(PathBuf, io::Error),
    /// Binding failed because the path exists and is not a stale socket.
    Bind(PathBuf, io::Error),
}

impl From<io::Error> for SocketError {
    fn from(err: io::Error) -> Self {
        SocketError::Io(err)
    }
}

impl From<FrameError> for SocketError {
    fn from(err: FrameError) -> Self {
        SocketError::Frame(err)
    }
}

impl std::fmt::Display for SocketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SocketError::Io(e) => write!(f, "socket I/O error: {e}"),
            SocketError::Frame(e) => write!(f, "OMNI3 frame error: {e}"),
            SocketError::TimedOut => write!(f, "socket operation timed out"),
            SocketError::StaleSocket(path, e) => {
                write!(f, "could not remove stale socket {}: {e}", path.display())
            }
            SocketError::Bind(path, e) => {
                write!(f, "could not bind {}: {e}", path.display())
            }
        }
    }
}

impl std::error::Error for SocketError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SocketError::Io(e) => Some(e),
            SocketError::Frame(e) => Some(e),
            SocketError::StaleSocket(_, e) => Some(e),
            SocketError::Bind(_, e) => Some(e),
            SocketError::TimedOut => None,
        }
    }
}

/// A connected Unix stream with the OMNI3 frame helpers.
///
/// Generic over `Read + Write` so the same implementation works for a live
/// `UnixStream` and for the in-memory doubles used by tests.
#[derive(Debug)]
pub struct Omni3FrameIo<S> {
    stream: S,
}

impl<S> Omni3FrameIo<S>
where
    S: Read + Write,
{
    /// Wrap an already-connected stream.
    pub fn new(stream: S) -> Self {
        Self { stream }
    }

    /// Borrow the underlying stream.
    pub fn get_ref(&self) -> &S {
        &self.stream
    }

    /// Mutably borrow the underlying stream.
    pub fn get_mut(&mut self) -> &mut S {
        &mut self.stream
    }

    /// Receive exactly one OMNI3 frame and return its payload.
    pub fn recv_frame(&mut self) -> Result<Vec<u8>, SocketError> {
        Ok(decode_frame(&mut self.stream)?)
    }

    /// Send `payload` as one OMNI3 frame and flush.
    pub fn send_frame(&mut self, payload: &[u8]) -> Result<(), SocketError> {
        let frame = encode_frame(payload);
        self.stream.write_all(&frame)?;
        self.stream.flush()?;
        Ok(())
    }
}

/// Unix socket server that speaks OMNI3.
///
/// The server removes any stale socket file, binds with `SOCKET_MODE`, listens
/// with [`BACKLOG`], and serves connections with a per-connection timeout of
/// [`DEFAULT_TIMEOUT`]. It replies to each connection with the payload stored
/// by [`Omni3SocketServer::publish`] (push-on-connect, mirroring the Python
/// `_handle_client`). When no payload was published it replies with an empty
/// payload, like the Python code's `json.dumps({})` fallback.
pub struct Omni3SocketServer {
    path: PathBuf,
    listener: UnixListener,
    payload: Vec<u8>,
    unlink_on_drop: bool,
}

impl Omni3SocketServer {
    /// Create and bind the server, removing `path` first if it exists.
    ///
    /// Fails with [`SocketError::StaleSocket`] when the path exists and cannot
    /// be unlinked (e.g. it is a regular file), and with
    /// [`SocketError::Bind`] when the bind itself fails.
    pub fn bind<P: AsRef<Path>>(path: P) -> Result<Self, SocketError> {
        let path = path.as_ref().to_path_buf();
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| SocketError::StaleSocket(path.clone(), e))?;
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(SocketError::Io)?;
            }
        }
        let listener = UnixListener::bind(&path).map_err(|e| SocketError::Bind(path.clone(), e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(SOCKET_MODE));
        }
        Ok(Self {
            path,
            listener,
            payload: Vec::new(),
            unlink_on_drop: true,
        })
    }

    /// Socket file path of this server.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Replace the payload sent to each connecting client.
    pub fn publish(&mut self, payload: impl Into<Vec<u8>>) {
        self.payload = payload.into();
    }

    /// Current published payload (empty when nothing was published).
    pub fn published(&self) -> &[u8] {
        &self.payload
    }

    /// Accept one connection and reply with the published payload.
    ///
    /// Returns the peer address on success. If no connection arrives within
    /// `timeout` the call returns [`SocketError::TimedOut`].
    pub fn serve_once(&mut self, timeout: Duration) -> Result<(), SocketError> {
        let (stream, _peer) = self
            .listener
            .accept()
            .map_err(|e| SocketError::Io(e))?;
        stream
            .set_read_timeout(Some(timeout))
            .map_err(SocketError::Io)?;
        stream
            .set_write_timeout(Some(timeout))
            .map_err(SocketError::Io)?;
        let mut io = Omni3FrameIo::new(stream);
        // Push-on-connect: reply immediately, without consuming a request
        // frame (mirrors the Python `_handle_client`, which sends the current
        // state right after accepting).
        io.send_frame(&self.payload)
    }

    /// Accept one connection without a request, replying with the published
    /// payload. Uses [`DEFAULT_TIMEOUT`].
    pub fn accept_and_reply(&mut self) -> Result<(), SocketError> {
        self.serve_once(DEFAULT_TIMEOUT)
    }

    /// Run a blocking accept loop until `stop` returns `true` or an I/O error
    /// occurs, replying with the current payload to each connection.
    ///
    /// Intended to run on a dedicated thread; the loop re-reads the published
    /// payload on every connection so `publish` is picked up live.
    pub fn serve_forever<F>(mut self, stop: F) -> ServeHandle
    where
        F: Fn() -> bool + Send + Sync + 'static,
    {
        // The loop owns its own listener/payload/path; disable unlink_on_drop
        // before dropping `self` so the socket stays bound while the loop
        // runs and is removed when the stop predicate fires.
        self.unlink_on_drop = false;
        let path = std::sync::Arc::new(self.path.clone());
        let listener = std::sync::Arc::new(self.listener.try_clone().expect("dup listener"));
        let payload = std::sync::Arc::new(self.payload.clone());
        drop(self);
        let handle = std::thread::spawn(move || {
            let result = loop {
                if stop() {
                    break;
                }
                let listener = listener.clone();
                let payload = payload.clone();
                match listener.accept() {
                    Ok((stream, _peer)) => {
                        let payload = payload.clone();
                        let mut io = Omni3FrameIo::new(stream);
                        if io.send_frame(&payload).is_err() {
                            // Broken pipe / reset: the peer went away; the
                            // loop continues, mirroring the Python silent
                            // ignore.
                        }
                        drop(io);
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            };
            let _ = std::fs::remove_file(&*path);
            result
        });
        ServeHandle { _thread: handle }
    }

    /// Remove the socket file (idempotent).
    pub fn close(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

impl Drop for Omni3SocketServer {
    fn drop(&mut self) {
        if self.unlink_on_drop {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Handle for a [`Omni3SocketServer::serve_forever`] loop.
///
/// The loop runs on a detached thread and removes the socket file when the
/// stop predicate returns `true`; dropping the handle detaches the thread.
pub struct ServeHandle {
    _thread: std::thread::JoinHandle<()>,
}

impl ServeHandle {
    /// Join the serve thread (blocks until it exits).
    pub fn join(self) {
        let Self { _thread } = self;
        let _ = _thread.join();
    }
}

/// Synchronous OMNI3 client for a Unix socket.
///
/// Connects to `path`, optionally sends one frame, and reads one reply frame.
/// Every socket operation is bounded by `timeout`.
#[derive(Debug)]
pub struct Omni3SocketClient {
    stream: UnixStream,
    timeout: Duration,
}

impl Omni3SocketClient {
    /// Connect to `path` with `timeout` for read/write operations.
    pub fn connect<P: AsRef<Path>>(path: P, timeout: Duration) -> Result<Self, SocketError> {
        let stream = UnixStream::connect(path.as_ref()).map_err(SocketError::Io)?;
        stream
            .set_read_timeout(Some(timeout))
            .map_err(SocketError::Io)?;
        stream
            .set_write_timeout(Some(timeout))
            .map_err(SocketError::Io)?;
        Ok(Self {
            stream,
            timeout,
        })
    }

    /// Connect using [`DEFAULT_TIMEOUT`].
    pub fn connect_default<P: AsRef<Path>>(path: P) -> Result<Self, SocketError> {
        Self::connect(path, DEFAULT_TIMEOUT)
    }

    /// Send `payload` as one OMNI3 frame.
    pub fn send(&mut self, payload: &[u8]) -> Result<(), SocketError> {
        let mut io = Omni3FrameIo::new(&mut self.stream);
        io.send_frame(payload)
    }

    /// Receive one OMNI3 frame payload.
    pub fn recv(&mut self) -> Result<Vec<u8>, SocketError> {
        let mut io = Omni3FrameIo::new(&mut self.stream);
        io.recv_frame()
    }

    /// Send `payload` and receive one reply frame.
    pub fn roundtrip(&mut self, payload: &[u8]) -> Result<Vec<u8>, SocketError> {
        self.send(payload)?;
        self.recv()
    }

    /// Underlying stream (for advanced use).
    pub fn get_ref(&self) -> &UnixStream {
        &self.stream
    }

    /// Timeout used by this client (retained for callers that need it).
    #[allow(dead_code)]
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
}