//! # Stream
//!
//! The blocking transport of a client not on io-free: [`Stream`] is one
//! `Read + Write` handle over a TCP socket, a Unix-domain socket or a TLS
//! session (`rustls` or `native-tls`), with the upgrade from plain to TLS a
//! STARTTLS flow needs.
//!
//! A stream is opened by one of the `connect_*` methods, each taking the
//! options its transport has and nothing more: a [`Proxy`] where there is
//! one to route through, [`Tls`] settings where there is a session to
//! secure, and the [`Retry`] strategy everywhere, honored by
//! [`crate::retry`].
//!
//! [`NetHost`](crate::net::NetHost) opens sockets of its own, never a
//! `Stream`: it shares the proxy and the TLS options with it, not the
//! handle.

#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::{
    error::Error,
    fmt,
    io::{self, Read, Write},
    net::TcpStream,
    path::Path,
    time::Duration,
};

use log::{debug, trace};
#[cfg(windows)]
use uds_windows::UnixStream;

use crate::{
    proxy::{Proxy, ProxyError},
    retry::Retry,
    tls::{Tls, TlsError},
};

/// Why a stream could not be opened or upgraded.
#[derive(Debug)]
pub enum StreamError {
    /// The Unix-domain socket could not be opened.
    UnixConnect(io::Error),
    /// The TCP connection could not be opened, directly or through its
    /// proxy.
    Proxy(ProxyError),
    /// The TLS session could not be set up.
    Tls(TlsError),
    /// The socket read deadline the retry strategy implies could not be
    /// armed.
    ReadTimeout(io::Error),
    /// A Unix-domain stream has no TCP socket to secure.
    UpgradeUnix,
    /// The stream is already wrapped in a TLS session.
    UpgradeTls,
}

impl fmt::Display for StreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnixConnect(_) => f.write_str("connect Unix-domain stream"),
            Self::Proxy(_) => f.write_str("connect TCP stream"),
            Self::Tls(_) => f.write_str("set up TLS session"),
            Self::ReadTimeout(_) => f.write_str("arm stream read deadline"),
            Self::UpgradeUnix => f.write_str("cannot upgrade Unix-domain stream to TLS"),
            Self::UpgradeTls => f.write_str("stream is already wrapped in TLS"),
        }
    }
}

impl Error for StreamError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::UnixConnect(err) | Self::ReadTimeout(err) => Some(err),
            Self::Proxy(err) => Some(err),
            Self::Tls(err) => Some(err),
            Self::UpgradeUnix | Self::UpgradeTls => None,
        }
    }
}

impl From<TlsError> for StreamError {
    fn from(err: TlsError) -> Self {
        Self::Tls(err)
    }
}

/// Blocking transport handle: TCP, Unix-domain or TLS, behind one
/// `Read + Write`.
#[derive(Debug)]
pub struct Stream {
    kind: StreamKind,
    host: String,
    /// What the stream does when a read or a write reports it is not
    /// ready, taken from the options it was opened with.
    ///
    /// Assigning [`Retry::Never`] is how a caller takes the
    /// not-ready failures back mid-connection, which is what a watcher
    /// entering IDLE does. Assigning a different [`Retry::Until`]
    /// changes the budget alone: the socket read deadline was armed at
    /// connect time, so a caller wanting a matching one calls
    /// [`set_read_timeout`](Self::set_read_timeout) beside it.
    pub retry: Retry,
}

impl Stream {
    /// Wraps `kind` in the handle and arms the socket read deadline
    /// `retry` implies, the one way a stream comes into existence.
    ///
    /// A budget cannot be spent against a socket that never returns, so
    /// [`Retry::Until`] is only enforceable with a deadline behind it.
    /// [`Retry::Never`] arms nothing, a caller wanting the not-ready
    /// failures being one that arms its own.
    fn new(kind: StreamKind, host: String, retry: Retry) -> Result<Self, StreamError> {
        let stream = Self { kind, host, retry };

        if let Retry::Until(timeout) = retry {
            stream
                .set_read_timeout(Some(timeout))
                .map_err(StreamError::ReadTimeout)?;
        }

        Ok(stream)
    }

    /// Opens a Unix-domain socket at `path`.
    pub fn connect_unix(
        path: impl AsRef<Path>,
        opts: UnixConnectOptions,
    ) -> Result<Self, StreamError> {
        debug!("connect unix stream");
        trace!("path: {}", path.as_ref().display());

        let unix = UnixStream::connect(path).map_err(StreamError::UnixConnect)?;
        let host = String::from("127.0.0.1");

        debug!("unix stream connected");
        Self::new(StreamKind::Unix(unix), host, opts.retry)
    }

    /// Opens a plain TCP connection to `host:port`.
    pub fn connect_tcp(
        host: impl ToString,
        port: u16,
        opts: TcpConnectOptions,
    ) -> Result<Self, StreamError> {
        let host = host.to_string();

        debug!("connect tcp stream");
        trace!("host: {host}");
        trace!("port: {port}");

        let tcp = opts
            .proxy
            .connect(&host, port)
            .map_err(StreamError::Proxy)?;

        debug!("tcp stream connected");
        Self::new(StreamKind::Tcp(tcp), host, opts.retry)
    }

    /// Opens a TCP connection and runs the TLS handshake (implicit TLS).
    pub fn connect_tls(
        host: impl ToString,
        port: u16,
        opts: TlsConnectOptions,
    ) -> Result<Self, StreamError> {
        let host = host.to_string();

        debug!("connect tls stream");
        trace!("host: {host}");
        trace!("port: {port}");

        let tcp = opts
            .proxy
            .connect(&host, port)
            .map_err(StreamError::Proxy)?;
        let kind = StreamKind::secure(&host, tcp, &opts.tls)?;

        Self::new(kind, host, opts.retry)
    }

    /// Wraps a plain TCP stream in a TLS session (STARTTLS upgrade).
    ///
    /// Fails on Unix-domain or already-TLS variants.
    pub fn upgrade_tls(self, tls: &Tls) -> Result<Self, StreamError> {
        match self.kind {
            StreamKind::Tcp(tcp) => {
                debug!("upgrade tcp stream to tls");
                trace!("host: {}", self.host);

                let kind = StreamKind::secure(&self.host, tcp, tls)?;

                Self::new(kind, self.host, self.retry)
            }
            StreamKind::Unix(_) => Err(StreamError::UpgradeUnix),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            StreamKind::Rustls(_) => Err(StreamError::UpgradeTls),
            #[cfg(feature = "native-tls")]
            StreamKind::NativeTls(_) => Err(StreamError::UpgradeTls),
        }
    }

    /// Sets the read timeout on the underlying socket; `None` blocks
    /// forever.
    ///
    /// Under [`Retry::Until`] this is the pace at which a stalled
    /// read wakes up to check the budget, not the deadline the caller
    /// sees: a shorter timeout than the budget only means more wakeups.
    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        match &self.kind {
            StreamKind::Tcp(s) => s.set_read_timeout(timeout),
            StreamKind::Unix(s) => s.set_read_timeout(timeout),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            StreamKind::Rustls(s) => s.sock.set_read_timeout(timeout),
            #[cfg(feature = "native-tls")]
            StreamKind::NativeTls(s) => s.get_ref().set_read_timeout(timeout),
        }
    }

    /// Toggles non-blocking mode on the underlying socket. Under a TLS
    /// variant it applies to the socket beneath the session, so reads and
    /// writes surface `WouldBlock` reliably (unlike a read timeout, which
    /// the TLS layer does not always propagate).
    ///
    /// Non-blocking mode wants [`Retry::Never`] beside it: the two
    /// settings are contradictory, a caller reaching for non-blocking
    /// mode wanting those `WouldBlock` failures that a retry strategy
    /// would spend its whole budget hiding.
    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        match &self.kind {
            StreamKind::Tcp(s) => s.set_nonblocking(nonblocking),
            StreamKind::Unix(s) => s.set_nonblocking(nonblocking),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            StreamKind::Rustls(s) => s.sock.set_nonblocking(nonblocking),
            #[cfg(feature = "native-tls")]
            StreamKind::NativeTls(s) => s.get_ref().set_nonblocking(nonblocking),
        }
    }
}

impl Read for Stream {
    /// Reads under the stream's [`Retry`] strategy: a socket
    /// reporting it is not ready costs an attempt, not the exchange.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.retry(|stream| stream.kind.read_once(buf))
    }
}

impl Write for Stream {
    /// Writes under the stream's [`Retry`] strategy, which is what
    /// makes the `write_all` built on top of it survive a socket that is
    /// momentarily full.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.retry(|stream| stream.kind.write_once(buf))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.retry(|stream| stream.kind.flush_once())
    }
}

/// Options for [`Stream::connect_unix`].
#[derive(Clone, Debug, Default)]
pub struct UnixConnectOptions {
    /// What the stream does when a read or a write reports it is not
    /// ready. Defaults to [`Retry::default`].
    ///
    /// A local socket has neither a proxy nor a TLS session to
    /// configure, which is why this is the whole of it.
    pub retry: Retry,
}

/// Options for [`Stream::connect_tcp`].
#[derive(Clone, Debug, Default)]
pub struct TcpConnectOptions {
    /// How the connection reaches its target. Defaults to
    /// [`Proxy::System`], resolved from the environment at connect time.
    pub proxy: Proxy,
    /// What the stream does when a read or a write reports it is not
    /// ready. Defaults to [`Retry::default`].
    pub retry: Retry,
}

/// Options for [`Stream::connect_tls`].
#[derive(Clone, Debug, Default)]
pub struct TlsConnectOptions {
    /// How the session is secured: provider, crypto, ALPN, an extra
    /// certificate to trust.
    pub tls: Tls,
    /// How the connection reaches its target. Defaults to
    /// [`Proxy::System`], resolved from the environment at connect time.
    pub proxy: Proxy,
    /// What the stream does when a read or a write reports it is not
    /// ready. Defaults to [`Retry::default`].
    pub retry: Retry,
}

#[derive(Debug)]
enum StreamKind {
    Tcp(TcpStream),
    Unix(UnixStream),
    #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
    Rustls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
    #[cfg(feature = "native-tls")]
    NativeTls(native_tls::TlsStream<TcpStream>),
}

/// The raw I/O, one attempt per call, under whichever variant is open.
impl StreamKind {
    /// Secures `tcp` for `host` with the provider `tls` picks.
    #[cfg(any(
        feature = "rustls-aws",
        feature = "rustls-ring",
        feature = "native-tls"
    ))]
    fn secure(host: &str, tcp: TcpStream, tls: &Tls) -> Result<Self, StreamError> {
        use crate::tls::{self, TlsProvider};

        match tls::tls_provider(tls.provider.as_ref())? {
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            TlsProvider::Rustls => {
                use std::sync::Arc;

                use rustls::{ClientConnection, StreamOwned};

                let config = tls::rustls_config(tls)?;
                let name = host.to_string().try_into().map_err(TlsError::ServerName)?;
                let conn = ClientConnection::new(Arc::new(config), name).map_err(TlsError::from)?;

                debug!("tls stream connected");
                Ok(Self::Rustls(Box::new(StreamOwned::new(conn, tcp))))
            }

            #[cfg(feature = "native-tls")]
            TlsProvider::NativeTls => {
                use native_tls::HandshakeError;

                let connector = tls::native_tls_builder(tls)?
                    .build()
                    .map_err(TlsError::from)?;
                let session = connector.connect(host, tcp).map_err(|err| match err {
                    HandshakeError::Failure(err) => TlsError::NativeTls(err),
                    HandshakeError::WouldBlock(_) => TlsError::HandshakeWouldBlock,
                })?;

                debug!("tls stream connected");
                Ok(Self::NativeTls(session))
            }

            #[allow(unreachable_patterns)]
            _ => unreachable!(),
        }
    }

    /// Refuses a TLS session when no provider is compiled in.
    #[cfg(not(feature = "rustls-aws"))]
    #[cfg(not(feature = "rustls-ring"))]
    #[cfg(not(feature = "native-tls"))]
    fn secure(_: &str, _: TcpStream, _: &Tls) -> Result<Self, StreamError> {
        let features = "`rustls-aws`, `rustls-ring` or `native-tls`";
        Err(TlsError::MissingFeature(features).into())
    }

    fn read_once(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            StreamKind::Tcp(s) => s.read(buf),
            StreamKind::Unix(s) => s.read(buf),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            StreamKind::Rustls(s) => s.read(buf),
            #[cfg(feature = "native-tls")]
            StreamKind::NativeTls(s) => s.read(buf),
        }
    }

    fn write_once(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            StreamKind::Tcp(s) => s.write(buf),
            StreamKind::Unix(s) => s.write(buf),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            StreamKind::Rustls(s) => s.write(buf),
            #[cfg(feature = "native-tls")]
            StreamKind::NativeTls(s) => s.write(buf),
        }
    }

    fn flush_once(&mut self) -> io::Result<()> {
        match self {
            StreamKind::Tcp(s) => s.flush(),
            StreamKind::Unix(s) => s.flush(),
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            StreamKind::Rustls(s) => s.flush(),
            #[cfg(feature = "native-tls")]
            StreamKind::NativeTls(s) => s.flush(),
        }
    }
}
