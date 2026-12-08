//! # Proxy error
//!
//! [`ProxyError`], why a proxy could not be parsed, resolved or connected
//! through.

use std::{error::Error, fmt, io};

use io_proxy::{
    client::ProxyClientError,
    http::connect::HttpCredentialsError,
    socks::v5::{address::Socks5AddressError, auth::Socks5CredentialsError},
};
use url::ParseError;

/// Why a proxy could not be parsed, resolved or connected through.
///
/// A proxy URL is shown by its scheme, host and port only, never its
/// userinfo, path or query, which may hold credentials.
#[derive(Debug)]
pub enum ProxyError {
    /// The proxy URL does not parse.
    UrlParse(ParseError),
    /// The proxy URL asks for TLS to the proxy, which is not supported.
    UrlTls(String),
    /// The proxy URL names no host.
    UrlHost(String),
    /// The proxy URL's username does not decode as UTF-8.
    UrlUser(String),
    /// The proxy URL's password does not decode as UTF-8.
    UrlPass(String),
    /// The proxy URL's credentials could never authenticate to SOCKS5.
    UrlSocks5Credentials {
        /// The proxy URL, as shown.
        location: String,
        /// Why.
        source: Socks5CredentialsError,
    },
    /// The proxy URL's HTTP username holds a colon.
    UrlHttpUser(String),
    /// The proxy URL's scheme names no supported proxy.
    UrlScheme {
        /// The scheme.
        scheme: String,
        /// The proxy URL, as shown.
        location: String,
    },
    /// An environment variable's value is not UTF-8.
    NotUtf8,
    /// An environment variable set does not name a proxy.
    Var {
        /// The variable, as spelled.
        name: &'static str,
        /// Why.
        source: Box<ProxyError>,
    },
    /// The target could not be connected to directly.
    Connect {
        /// The target host.
        host: String,
        /// The target port.
        port: u16,
        /// Why.
        source: io::Error,
    },
    /// The SOCKS5 proxy could not be connected to.
    Socks5Connect {
        /// The proxy host.
        host: String,
        /// The proxy port.
        port: u16,
        /// Why.
        source: io::Error,
    },
    /// The HTTP proxy could not be connected to.
    HttpConnect {
        /// The proxy host.
        host: String,
        /// The proxy port.
        port: u16,
        /// Why.
        source: io::Error,
    },
    /// The timeouts of the socket to the proxy could not be set.
    Timeout(io::Error),
    /// The target cannot be carried by a SOCKS5 request.
    Socks5Target(Socks5AddressError),
    /// The credentials could never authenticate to SOCKS5.
    Socks5Credentials(Socks5CredentialsError),
    /// The credentials could never authenticate to an HTTP proxy.
    HttpCredentials(HttpCredentialsError),
    /// The SOCKS5 handshake failed.
    Socks5Handshake {
        /// The target host.
        host: String,
        /// The target port.
        port: u16,
        /// Why.
        source: ProxyClientError,
    },
    /// The HTTP `CONNECT` handshake failed.
    HttpHandshake {
        /// The target host.
        host: String,
        /// The target port.
        port: u16,
        /// Why.
        source: ProxyClientError,
    },
}

impl fmt::Display for ProxyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UrlParse(_) => f.write_str("parse proxy url"),
            Self::UrlTls(location) => write!(
                f,
                "proxy url {location} asks for TLS to the proxy, which is not \
                 supported: a proxy speaking plain HTTP is named `http://`"
            ),
            Self::UrlHost(location) => write!(f, "proxy url {location} has no host"),
            Self::UrlUser(location) => {
                write!(f, "proxy url {location} has a username that is not UTF-8")
            }
            Self::UrlPass(location) => {
                write!(f, "proxy url {location} has a password that is not UTF-8")
            }
            Self::UrlSocks5Credentials { location, .. } => {
                write!(f, "proxy url {location} has invalid SOCKS5 credentials")
            }
            Self::UrlHttpUser(location) => write!(
                f,
                "proxy url {location} has a username holding a colon, which Basic \
                 authentication cannot carry"
            ),
            Self::UrlScheme { scheme, location } => {
                write!(f, "unsupported proxy scheme `{scheme}` in {location}")
            }
            Self::NotUtf8 => f.write_str("value is not UTF-8"),
            Self::Var { name, .. } => write!(f, "invalid {name}"),
            Self::Connect { host, port, .. } => write!(f, "connect {host}:{port}"),
            Self::Socks5Connect { host, port, .. } => {
                write!(f, "connect socks5 proxy {host}:{port}")
            }
            Self::HttpConnect { host, port, .. } => write!(f, "connect http proxy {host}:{port}"),
            Self::Timeout(_) => f.write_str("set proxy socket timeouts"),
            Self::Socks5Target(_) => f.write_str("invalid SOCKS5 target"),
            Self::Socks5Credentials(_) => f.write_str("invalid SOCKS5 credentials"),
            Self::HttpCredentials(_) => f.write_str("invalid HTTP proxy credentials"),
            Self::Socks5Handshake { host, port, .. } => {
                write!(f, "socks5 handshake to {host}:{port}")
            }
            Self::HttpHandshake { host, port, .. } => write!(f, "http connect to {host}:{port}"),
        }
    }
}

impl Error for ProxyError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::UrlParse(err) => Some(err),
            Self::UrlSocks5Credentials { source, .. } => Some(source),
            Self::Var { source, .. } => Some(source),
            Self::Connect { source, .. }
            | Self::Socks5Connect { source, .. }
            | Self::HttpConnect { source, .. } => Some(source),
            Self::Timeout(err) => Some(err),
            Self::Socks5Target(err) => Some(err),
            Self::Socks5Credentials(err) => Some(err),
            Self::HttpCredentials(err) => Some(err),
            Self::Socks5Handshake { source, .. } | Self::HttpHandshake { source, .. } => {
                Some(source)
            }
            Self::UrlTls(_)
            | Self::UrlHost(_)
            | Self::UrlUser(_)
            | Self::UrlPass(_)
            | Self::UrlHttpUser(_)
            | Self::UrlScheme { .. }
            | Self::NotUtf8 => None,
        }
    }
}
