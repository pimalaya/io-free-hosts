//! # Net connect
//!
//! The streams [`NetHost`] opens: TCP through the [proxy](crate::proxy) of
//! a profile, secured at once for a TLS endpoint, or Unix-domain; and the
//! TCP streams a server application accepted and hands over.

#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::{io, net::TcpStream};

use io_free::net::{
    Handle, NetError,
    connect::{NetEndpoint, NetProfile},
};
use log::{debug, trace};
#[cfg(windows)]
use uds_windows::UnixStream;

use crate::{
    net::{
        NetHost, NetStream, settings,
        socket::{NetRawSocket, NetSocket, socket_timeout},
        tls::secure,
        transport::NetTransport,
    },
    proxy::ProxyError,
};

impl NetHost {
    /// Opens a stream with the settings of `profile`, running the
    /// handshake first when the endpoint is TLS.
    ///
    /// Fails before opening any socket when the host holds no such
    /// profile. Handles count from 0, so the first stream of a host is the
    /// one a single-stream client names with its constant handle. The
    /// connect timeout bounds the connect, the proxy and the handshake
    /// ([`NetHost::set_connect_timeout`]).
    pub fn connect(
        &mut self,
        endpoint: NetEndpoint,
        profile: NetProfile,
    ) -> Result<Handle, NetError> {
        let settings = settings(&mut self.profiles, profile)?;
        let timeout = self.connect_timeout.map(socket_timeout);
        let connect_failed = |err: ProxyError| match timeout {
            Some(_) if err.timed_out() => NetError::TimedOut,
            _ => NetError::failed(err),
        };

        let (transport, host) = match endpoint {
            NetEndpoint::Tcp { host, port } => {
                debug!("connect tcp stream");
                trace!("host: {host}");
                trace!("port: {port}");

                let tcp = settings.proxy.connect_within(&host, port, timeout);
                let tcp = tcp.map_err(connect_failed)?;
                let socket = NetSocket::opened(tcp, timeout).map_err(NetError::failed)?;
                (NetTransport::Plain(socket), host)
            }
            NetEndpoint::Tls { host, port, alpn } => {
                debug!("connect tls stream");
                trace!("host: {host}");
                trace!("port: {port}");

                let tcp = settings.proxy.connect_within(&host, port, timeout);
                let tcp = tcp.map_err(connect_failed)?;
                let socket = NetSocket::opened(tcp, timeout).map_err(NetError::failed)?;
                (secure(settings, socket, &host, alpn, timeout)?, host)
            }
            NetEndpoint::Unix(path) => {
                debug!("connect unix stream");
                trace!("path: {path}");

                let unix = UnixStream::connect(&path).map_err(NetError::failed)?;
                let socket = NetSocket::new(NetRawSocket::Unix(unix));
                (NetTransport::Plain(socket), String::new())
            }
        };

        Ok(self.insert(transport, host, profile))
    }

    /// Takes in a TCP stream the application opened, a server's accepted
    /// connection, and gives it a handle for its coroutine to read, write
    /// and accept TLS on ([`NetHost::tls_accept`]).
    ///
    /// The stream keeps the timeouts it carries until a request asks
    /// others. It names no host, so it cannot be upgraded as a client.
    pub fn adopt(&mut self, tcp: TcpStream) -> io::Result<Handle> {
        let socket = NetSocket::adopted(tcp)?;
        let transport = NetTransport::Plain(socket);

        Ok(self.insert(transport, String::new(), NetProfile::default()))
    }

    /// Keeps `transport` behind the next handle.
    fn insert(&mut self, transport: NetTransport, host: String, profile: NetProfile) -> Handle {
        let handle = self.handle();

        self.streams.push(NetStream {
            handle,
            transport,
            host,
            profile,
        });

        handle
    }
}
