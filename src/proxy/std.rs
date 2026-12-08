//! # Proxy std
//!
//! The blocking connect through a [`Proxy`], running io-proxy's handshakes
//! with its std pump.

use std::{
    error::Error,
    io,
    net::{Ipv6Addr, TcpStream, ToSocketAddrs},
    time::Duration,
};

use io_proxy::{
    client::run,
    http::connect::{HttpCredentials, http_connect},
    socks::v5::{address::Socks5Address, auth::Socks5Credentials, connect::socks5_connect},
};
use log::debug;

use crate::proxy::{Proxy, error::ProxyError};

impl ProxyError {
    /// Whether a socket timeout passing caused this error, at any depth.
    pub(crate) fn timed_out(&self) -> bool {
        let mut err: Option<&(dyn Error + 'static)> = Some(self);

        while let Some(cause) = err {
            let timeout = cause.downcast_ref::<io::Error>().is_some_and(|err| {
                matches!(
                    err.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                )
            });

            if timeout {
                return true;
            }

            err = cause.source();
        }

        false
    }
}

impl Proxy {
    /// Opens a TCP stream to `host:port` through this proxy, positioned at
    /// the start of the tunnel.
    ///
    /// [`Self::System`] is resolved here, so `no_proxy` sees the target. An
    /// IPv6 literal is taken with or without brackets.
    pub fn connect(&self, host: &str, port: u16) -> Result<TcpStream, ProxyError> {
        self.connect_within(host, port, None)
    }

    /// Opens a stream as [`Self::connect`] does, each socket operation
    /// waiting `timeout` at most; the stream keeps it as its timeouts.
    pub(crate) fn connect_within(
        &self,
        host: &str,
        port: u16,
        timeout: Option<Duration>,
    ) -> Result<TcpStream, ProxyError> {
        let literal = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'));

        let host = match literal {
            Some(ip) if ip.parse::<Ipv6Addr>().is_ok() => ip,
            _ => host,
        };

        let (proxy, source) = match self {
            Self::System => Self::from_env(host)?,
            other => (other.clone(), "config"),
        };

        match &proxy {
            Self::None => {
                debug!("connect {host}:{port} directly (source: {source})");

                tcp_connect(host, port, timeout).map_err(|source| ProxyError::Connect {
                    host: host.to_string(),
                    port,
                    source,
                })
            }
            Self::Socks5 {
                host: phost,
                port: pport,
                auth,
            } => {
                debug!("connect {host}:{port} via socks5 proxy {phost}:{pport} (source: {source})");

                let tcp = tcp_connect(phost, *pport, timeout);
                let mut tcp = tcp.map_err(|source| ProxyError::Socks5Connect {
                    host: phost.clone(),
                    port: *pport,
                    source,
                })?;
                tcp_bound(&tcp, timeout).map_err(ProxyError::Timeout)?;

                let target = Socks5Address::new(host, port).map_err(ProxyError::Socks5Target)?;
                let credentials = match auth {
                    Some(auth) => Some(
                        Socks5Credentials::new(&auth.user, auth.pass.clone())
                            .map_err(ProxyError::Socks5Credentials)?,
                    ),
                    None => None,
                };

                let handshake =
                    |io, handle| socks5_connect(io, handle, &target, credentials.as_ref());
                run(&mut tcp, handshake).map_err(|source| ProxyError::Socks5Handshake {
                    host: host.to_string(),
                    port,
                    source,
                })?;

                Ok(tcp)
            }
            Self::Http {
                host: phost,
                port: pport,
                auth,
            } => {
                debug!("connect {host}:{port} via http proxy {phost}:{pport} (source: {source})");

                let tcp = tcp_connect(phost, *pport, timeout);
                let mut tcp = tcp.map_err(|source| ProxyError::HttpConnect {
                    host: phost.clone(),
                    port: *pport,
                    source,
                })?;
                tcp_bound(&tcp, timeout).map_err(ProxyError::Timeout)?;

                let credentials = match auth {
                    Some(auth) => Some(
                        HttpCredentials::new(&auth.user, auth.pass.clone())
                            .map_err(ProxyError::HttpCredentials)?,
                    ),
                    None => None,
                };

                let handshake =
                    |io, handle| http_connect(io, handle, host, port, credentials.as_ref());
                run(&mut tcp, handshake).map_err(|source| ProxyError::HttpHandshake {
                    host: host.to_string(),
                    port,
                    source,
                })?;

                Ok(tcp)
            }
            Self::System => unreachable!("System proxy resolved before match"),
        }
    }
}

/// Connects to `host:port`, each resolved address waiting `timeout` at
/// most, the last failure answering when none connects.
fn tcp_connect(host: &str, port: u16, timeout: Option<Duration>) -> io::Result<TcpStream> {
    let Some(timeout) = timeout else {
        return TcpStream::connect((host, port));
    };

    let mut last = None;

    for addr in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(tcp) => return Ok(tcp),
            Err(err) => last = Some(err),
        }
    }

    Err(last.unwrap_or_else(|| {
        let err = "Could not resolve to any address";
        io::Error::new(io::ErrorKind::InvalidInput, err)
    }))
}

/// Bounds each read and write of `tcp` to `timeout`, when given.
fn tcp_bound(tcp: &TcpStream, timeout: Option<Duration>) -> io::Result<()> {
    if timeout.is_some() {
        tcp.set_read_timeout(timeout)?;
        tcp.set_write_timeout(timeout)?;
    }

    Ok(())
}
