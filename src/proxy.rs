//! # Proxy
//!
//! How a connection reaches its target: directly, through a SOCKS5 or an
//! HTTP `CONNECT` tunnel, or as the environment says. [`Proxy`] is parsed
//! from a URL (url) or resolved from the environment (env); the runtime
//! submodules connect through it with io-proxy's handshakes.
//!
//! The target stays opaque to the proxy and TLS terminates at the target.
//! Credentials never reach the logs.

#[cfg(feature = "std")]
mod env;
pub mod error;
#[cfg(feature = "std")]
mod std;
mod url;

use secrecy::SecretString;

/// The credentials of a proxy, the password redacted from [`Debug`].
#[derive(Clone, Debug)]
pub struct ProxyAuth {
    /// The username.
    pub user: String,
    /// The password.
    pub pass: SecretString,
}

/// How a TCP connection reaches its target.
#[derive(Clone, Debug, Default)]
pub enum Proxy {
    /// A direct connection.
    None,
    /// A SOCKS5 tunnel (RFC 1928), the proxy resolving the target name.
    Socks5 {
        /// The proxy host.
        host: String,
        /// The proxy port.
        port: u16,
        /// Username/password authentication (RFC 1929).
        auth: Option<ProxyAuth>,
    },
    /// An HTTP `CONNECT` tunnel.
    Http {
        /// The proxy host.
        host: String,
        /// The proxy port.
        port: u16,
        /// `Proxy-Authorization: Basic` credentials.
        auth: Option<ProxyAuth>,
    },
    /// Resolved from the environment at connect time, the default.
    ///
    /// Loopback and `no_proxy` matches go direct. Otherwise the first set
    /// of `all_proxy`, `ALL_PROXY`, `https_proxy`, `HTTPS_PROXY` is the
    /// only one read, a value that is not a proxy URL failing the connect.
    #[default]
    System,
}
