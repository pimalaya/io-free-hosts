//! # Proxy
//!
//! How a connection reaches its target. [`Proxy`] selects it: directly,
//! through a SOCKS5 proxy, through an HTTP `CONNECT` proxy, or, the
//! default, resolved from the environment at connect time. Both
//! [`Stream`](crate::stream::Stream) and [`NetHost`](crate::net::NetHost)
//! connect through it, so proxy support is uniform across protocols.
//!
//! Only the tunnel model is implemented: the target host and port stay
//! opaque to the proxy, TLS still terminates at the target, and certificate
//! validation stays bound to the target host. Plaintext HTTP forward
//! proxying (absolute-URI request lines) is not supported.
//!
//! The handshakes are io-proxy's coroutines, run over the socket with its
//! blocking pump. This module owns what comes before them: parsing a proxy
//! URL, reading the environment, the `no_proxy` bypass and the TCP connect.
//! Credentials never reach the logs.

use std::{
    env,
    error::Error,
    ffi::OsString,
    fmt, io,
    net::{Ipv6Addr, TcpStream, ToSocketAddrs},
    time::Duration,
};

use io_proxy::{
    client::{ProxyClientError, run},
    http::connect::{HttpCredentials, HttpCredentialsError, http_connect},
    socks::v5::{
        address::{Socks5Address, Socks5AddressError},
        auth::{Socks5Credentials, Socks5CredentialsError},
        connect::socks5_connect,
    },
};
use log::debug;
use percent_encoding::percent_decode_str;
use secrecy::SecretString;
use url::Url;

/// Why a proxy could not be parsed, resolved or connected through.
///
/// A proxy URL is shown by its scheme, host and port only, never its
/// userinfo, path or query, which may hold credentials.
#[derive(Debug)]
pub enum ProxyError {
    /// The proxy URL does not parse.
    UrlParse(url::ParseError),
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

impl ProxyError {
    /// Whether a socket operation whose timeout passed caused this error: a
    /// timeout reads as [`io::ErrorKind::TimedOut`] or, on Unix,
    /// [`io::ErrorKind::WouldBlock`], at any depth of the source chain.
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

/// Username/password credentials for a proxy.
///
/// The password is held in a [`SecretString`] and redacted from the
/// [`Debug`] output.
#[derive(Clone, Debug)]
pub struct ProxyAuth {
    /// Proxy username.
    pub user: String,
    /// Proxy password.
    pub pass: SecretString,
}

/// How a TCP connection reaches its target.
#[derive(Clone, Debug, Default)]
pub enum Proxy {
    /// Direct connection, no proxy.
    None,
    /// Tunnel through a SOCKS5 proxy (RFC 1928); the proxy resolves the
    /// target hostname (socks5h semantics).
    Socks5 {
        /// Proxy host.
        host: String,
        /// Proxy port.
        port: u16,
        /// Optional username/password authentication (RFC 1929).
        auth: Option<ProxyAuth>,
    },
    /// Tunnel through an HTTP proxy via the `CONNECT` method.
    Http {
        /// Proxy host.
        host: String,
        /// Proxy port.
        port: u16,
        /// Optional `Proxy-Authorization: Basic` credentials.
        auth: Option<ProxyAuth>,
    },
    /// Resolve from the environment at connect time (default).
    ///
    /// A `no_proxy` match (plus loopback, always) bypasses the proxy;
    /// otherwise `all_proxy` wins, then `https_proxy`. Both the lowercase
    /// and uppercase spellings are read, lowercase first, an empty value
    /// counting as unset. Only the first variable set is read: a value
    /// that is not a proxy URL ([`Self::from_url`]) fails the connect,
    /// naming the variable and the cause, rather than going on to the
    /// next variable or connecting directly.
    #[default]
    System,
}

impl Proxy {
    /// Parses a proxy URL such as `socks5://user:pass@host:1080` or
    /// `http://proxy.corp:3128`.
    ///
    /// `socks5`, `socks5h` and `socks` map to [`Self::Socks5`]; `http`
    /// maps to [`Self::Http`] (`CONNECT` tunnelling). `https` fails, with
    /// or without credentials: it means TLS between the client and the
    /// proxy, which this crate does not speak, and taking it as plain
    /// HTTP would send a `Proxy-Authorization` believed encrypted in
    /// clear. A proxy speaking plain HTTP is named `http://`.
    ///
    /// A username makes credentials, the password empty when absent. Both
    /// are percent-decoded as UTF-8, so `al%40ice` authenticates as
    /// `al@ice`. Credentials that could never authenticate fail here: a
    /// username or password that does not decode, SOCKS5 credentials
    /// outside the 1 to 255 bytes of RFC 1929 (a username without a
    /// password included), an HTTP username holding a colon, which RFC
    /// 7617 forbids.
    pub fn from_url(raw: &str) -> Result<Self, ProxyError> {
        let url = Url::parse(raw).map_err(ProxyError::UrlParse)?;

        if url.scheme() == "https" {
            return Err(ProxyError::UrlTls(url_location(&url)));
        }

        let Some(host) = url.host_str() else {
            return Err(ProxyError::UrlHost(url_location(&url)));
        };
        let host = host.to_string();

        let auth = match url.username() {
            "" => None,
            user => {
                let Ok(user) = percent_decode_str(user).decode_utf8() else {
                    return Err(ProxyError::UrlUser(url_location(&url)));
                };

                let pass = url.password().unwrap_or_default();
                let Ok(pass) = percent_decode_str(pass).decode_utf8() else {
                    return Err(ProxyError::UrlPass(url_location(&url)));
                };

                Some(ProxyAuth {
                    user: user.into_owned(),
                    pass: SecretString::from(pass.into_owned()),
                })
            }
        };

        match url.scheme() {
            "socks5" | "socks5h" | "socks" => {
                if let Some(auth) = &auth {
                    let credentials = Socks5Credentials::new(&auth.user, auth.pass.clone());
                    credentials.map_err(|source| ProxyError::UrlSocks5Credentials {
                        location: url_location(&url),
                        source,
                    })?;
                }

                let port = url_port(raw, &url).unwrap_or(1080);
                Ok(Self::Socks5 { host, port, auth })
            }
            "http" => {
                if let Some(auth) = &auth {
                    let credentials = HttpCredentials::new(&auth.user, auth.pass.clone());
                    credentials.map_err(|_| ProxyError::UrlHttpUser(url_location(&url)))?;
                }

                let port = url_port(raw, &url).unwrap_or(8080);
                Ok(Self::Http { host, port, auth })
            }
            scheme => Err(ProxyError::UrlScheme {
                scheme: scheme.to_string(),
                location: url_location(&url),
            }),
        }
    }

    /// Opens a plain [`TcpStream`] to `host:port`, tunnelling through
    /// this proxy.
    ///
    /// [`Self::System`] is resolved against the environment here (never
    /// before), so `no_proxy` sees the actual target. On success the
    /// returned stream is positioned at the start of the tunnel, ready
    /// for the caller's TLS handshake or plaintext protocol.
    ///
    /// [`Self::System`] fails when the first proxy variable set in the
    /// environment is not a proxy URL (an `https` one included), rather
    /// than connecting directly ([`Self::from_url`]).
    ///
    /// An IPv6 literal is taken with or without its URL brackets.
    pub fn connect(&self, host: &str, port: u16) -> Result<TcpStream, ProxyError> {
        self.connect_within(host, port, None)
    }

    /// Opens a plain [`TcpStream`] as [`Self::connect`] does, each socket
    /// operation waiting `timeout` at most: the connect to each address
    /// `host` (or the proxy's host) resolves to, then the reads and
    /// writes of the proxy's handshake.
    ///
    /// The name resolution waits for ever whatever `timeout`. A proxied
    /// stream keeps `timeout` as its read and write timeouts, for the
    /// caller to remove once its own handshake is done.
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

    /// Resolves [`Self::System`] against the environment for
    /// `target_host`, returning the concrete proxy and a label naming
    /// the source (for logs).
    ///
    /// Fails as [`Self::from_vars`] does, a `no_proxy` match bypassing
    /// the variables unread.
    fn from_env(target_host: &str) -> Result<(Self, &'static str), ProxyError> {
        if Self::bypasses(target_host) {
            return Ok((Self::None, "no_proxy"));
        }

        Self::from_vars(|name| env::var_os(name))
    }

    /// Resolves the proxy the first set of `all_proxy`, `ALL_PROXY`,
    /// `https_proxy` and `HTTPS_PROXY` names, `var` reading each
    /// variable, returning it with the variable's name (for logs), or
    /// [`Self::None`] when none is set. An empty value counts as unset.
    ///
    /// The first variable set is the only one read: when its value is
    /// not UTF-8 or not a proxy URL ([`Self::from_url`]), the resolution
    /// fails, naming the variable and the cause, never the credentials,
    /// rather than going on to the next variable or to a direct
    /// connection, so a typo never bypasses the proxy the user asked for.
    fn from_vars(
        var: impl Fn(&str) -> Option<OsString>,
    ) -> Result<(Self, &'static str), ProxyError> {
        for name in ["all_proxy", "ALL_PROXY", "https_proxy", "HTTPS_PROXY"] {
            let Some(raw) = var(name).filter(|raw| !raw.is_empty()) else {
                continue;
            };

            let proxy = match raw.into_string() {
                Ok(raw) => Self::from_url(&raw),
                Err(_) => Err(ProxyError::NotUtf8),
            };

            let proxy = proxy.map_err(|err| ProxyError::Var {
                name,
                source: Box::new(err),
            })?;

            return Ok((proxy, name));
        }

        Ok((Self::None, "direct"))
    }

    /// Whether `host` bypasses the proxy: loopback always, a proxy having
    /// no way to reach the caller's own machine, plus any `no_proxy` entry
    /// (suffix match, or `*` for everything).
    fn bypasses(host: &str) -> bool {
        let host = host.trim().trim_end_matches('.').to_ascii_lowercase();

        if host == "localhost"
            || host.ends_with(".localhost")
            || host == "127.0.0.1"
            || host == "::1"
        {
            return true;
        }

        let Some(no_proxy) = Self::env_var("no_proxy") else {
            return false;
        };

        for entry in no_proxy.split(',') {
            let entry = entry
                .trim()
                .trim_start_matches('.')
                .trim_end_matches('.')
                .to_ascii_lowercase();

            if entry.is_empty() {
                continue;
            }
            if entry == "*" {
                return true;
            }
            if host == entry || host.ends_with(&format!(".{entry}")) {
                return true;
            }
        }

        false
    }

    /// Reads an environment proxy variable, lowercase spelling first
    /// then uppercase, treating an empty value as unset.
    fn env_var(lower: &str) -> Option<String> {
        let non_empty = |v: String| if v.is_empty() { None } else { Some(v) };
        env::var(lower)
            .ok()
            .and_then(non_empty)
            .or_else(|| env::var(lower.to_uppercase()).ok().and_then(non_empty))
    }
}

/// The scheme, host and port of `url`, all an error or a log shows of
/// a proxy URL: its userinfo, path and query may hold credentials.
///
/// A URL with no host shows its scheme only when it is a proxy scheme: a
/// value written without one, `alice:secret@proxy:3128`, parses with the
/// username as its scheme.
fn url_location(url: &Url) -> String {
    let scheme = url.scheme();

    match (url.host_str(), url.port()) {
        (Some(host), Some(port)) => format!("{scheme}://{host}:{port}"),
        (Some(host), None) => format!("{scheme}://{host}"),
        (None, _) if matches!(scheme, "socks5" | "socks5h" | "socks" | "http" | "https") => {
            format!("{scheme}:")
        }
        (None, _) => String::from("without a `scheme://`"),
    }
}

/// The port the proxy URL `raw`, parsed as `url`, names, if any.
///
/// The URL parser drops a port equal to its scheme's default, so the
/// authority of `raw` tells an explicit `http://proxy:80` from a bare
/// `http://proxy`, which takes the proxy default instead.
fn url_port(raw: &str, url: &Url) -> Option<u16> {
    if let Some(port) = url.port() {
        return Some(port);
    }

    let (_, rest) = raw.split_once("://")?;
    let authority = rest.split(['/', '\\', '?', '#']).next()?;
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = host.rsplit_once(']').map_or(host, |(_, port)| port);
    let (_, digits) = host.rsplit_once(':')?;

    if digits.trim().is_empty() {
        return None;
    }

    url.port_or_known_default()
}

/// Connects to `host:port`, trying each address it resolves to for
/// `timeout` at most, the last failure answering when none connects.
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

#[cfg(test)]
mod tests {
    use std::{error::Error, ffi::OsString};

    use crate::proxy::Proxy;

    /// Reads the variables of `set` as [`Proxy::from_vars`] reads the
    /// environment, any other being unset.
    fn vars(set: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |name| {
            set.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(*value))
        }
    }

    /// The message of `err` followed by those of its sources, each after
    /// a colon.
    fn chain(err: &dyn Error) -> String {
        let mut shown = err.to_string();
        let mut source = err.source();

        while let Some(err) = source {
            shown.push_str(": ");
            shown.push_str(&err.to_string());
            source = err.source();
        }

        shown
    }

    #[cfg(unix)]
    #[test]
    fn from_vars_fails_on_a_variable_that_is_not_utf8() {
        use std::os::unix::ffi::OsStringExt;

        let var = |name: &str| match name {
            "all_proxy" => Some(OsString::from_vec(
                b"socks5://al\xffice:hunter2@host".to_vec(),
            )),
            "https_proxy" => Some(OsString::from("http://proxy.corp:3128")),
            _ => None,
        };
        let err = Proxy::from_vars(var).unwrap_err();

        assert_eq!(chain(&err), "invalid all_proxy: value is not UTF-8");
    }

    #[test]
    fn from_vars_fails_on_an_https_proxy_rather_than_going_direct() {
        let var = vars(&[("https_proxy", "https://alice:hunter2@proxy.corp:3128")]);
        let err = Proxy::from_vars(var).unwrap_err();
        assert_eq!(
            chain(&err),
            "invalid https_proxy: proxy url https://proxy.corp:3128 asks for TLS \
             to the proxy, which is not supported: a proxy speaking plain HTTP is \
             named `http://`"
        );

        let var = vars(&[
            ("all_proxy", "https://proxy.corp"),
            ("https_proxy", "http://proxy.corp:3128"),
        ]);
        let err = Proxy::from_vars(var).unwrap_err();
        assert!(
            chain(&err).starts_with("invalid all_proxy: proxy url https://proxy.corp "),
            "got {}",
            chain(&err)
        );
    }

    #[test]
    fn from_vars_fails_on_a_malformed_variable_rather_than_trying_the_next_one() {
        let var = vars(&[
            ("all_proxy", "htp://proxy.corp:3128"),
            ("https_proxy", "http://proxy.corp:3128"),
        ]);
        let err = Proxy::from_vars(var).unwrap_err();

        assert_eq!(
            chain(&err),
            "invalid all_proxy: unsupported proxy scheme `htp` in htp://proxy.corp:3128"
        );
    }

    #[test]
    fn from_vars_fails_on_each_kind_of_malformed_variable_rather_than_going_direct() {
        let cases: [(&'static [(&'static str, &'static str)], &str); 8] = [
            (
                &[("all_proxy", "htp://proxy.corp:3128")],
                "invalid all_proxy: unsupported proxy scheme `htp` in htp://proxy.corp:3128",
            ),
            (
                &[("https_proxy", "sock5://proxy.corp")],
                "invalid https_proxy: unsupported proxy scheme `sock5` in sock5://proxy.corp",
            ),
            (
                &[("https_proxy", "proxy.corp:3128")],
                "invalid https_proxy: proxy url without a `scheme://` has no host",
            ),
            (
                &[("all_proxy", "http://proxy.corp:99999")],
                "invalid all_proxy: parse proxy url: invalid port number",
            ),
            (
                &[("https_proxy", "https://proxy corp:3128")],
                "invalid https_proxy: parse proxy url: invalid international domain name",
            ),
            (
                &[("all_proxy", "socks5://alice@proxy.corp:1080")],
                "invalid all_proxy: proxy url socks5://proxy.corp:1080 has invalid \
                 SOCKS5 credentials: SOCKS5 password empty (min 1 byte)",
            ),
            (
                &[("https_proxy", "http://al%FFice:hunter2@proxy.corp")],
                "invalid https_proxy: proxy url http://proxy.corp has a username \
                 that is not UTF-8",
            ),
            (
                &[("HTTPS_PROXY", "socks5://alice:hunt%FFer2@proxy.corp")],
                "invalid HTTPS_PROXY: proxy url socks5://proxy.corp has a password \
                 that is not UTF-8",
            ),
        ];

        for (set, expected) in cases {
            let err = Proxy::from_vars(vars(set)).unwrap_err();
            assert_eq!(chain(&err), expected);
        }
    }

    #[test]
    fn from_vars_takes_an_empty_variable_as_unset() {
        let var = vars(&[("all_proxy", ""), ("https_proxy", "http://proxy.corp:3128")]);
        let (proxy, source) = Proxy::from_vars(var).unwrap();
        assert!(
            matches!(proxy, Proxy::Http { port: 3128, .. }),
            "got {proxy:?}"
        );
        assert_eq!(source, "https_proxy");

        let var = vars(&[("all_proxy", ""), ("ALL_PROXY", "socks5://proxy.corp")]);
        let (proxy, source) = Proxy::from_vars(var).unwrap();
        assert!(
            matches!(proxy, Proxy::Socks5 { port: 1080, .. }),
            "got {proxy:?}"
        );
        assert_eq!(source, "ALL_PROXY");

        let var = vars(&[("all_proxy", ""), ("HTTPS_PROXY", "")]);
        let (proxy, source) = Proxy::from_vars(var).unwrap();
        assert!(matches!(proxy, Proxy::None), "got {proxy:?}");
        assert_eq!(source, "direct");
    }

    #[test]
    fn from_vars_reads_only_the_first_variable_set() {
        let var = vars(&[
            ("all_proxy", "socks5://proxy.corp"),
            ("https_proxy", "htp://alice:hunter2@proxy.corp:3128"),
        ]);
        let (proxy, source) = Proxy::from_vars(var).unwrap();
        assert!(matches!(proxy, Proxy::Socks5 { .. }), "got {proxy:?}");
        assert_eq!(source, "all_proxy");

        let var = vars(&[
            ("all_proxy", "http://proxy.corp:3128"),
            ("ALL_PROXY", "sock5://proxy.corp"),
        ]);
        let (proxy, source) = Proxy::from_vars(var).unwrap();
        assert!(matches!(proxy, Proxy::Http { .. }), "got {proxy:?}");
        assert_eq!(source, "all_proxy");

        let var = vars(&[
            ("all_proxy", "sock5://proxy.corp"),
            ("ALL_PROXY", "socks5://proxy.corp"),
        ]);
        let err = Proxy::from_vars(var).unwrap_err();
        assert_eq!(
            chain(&err),
            "invalid all_proxy: unsupported proxy scheme `sock5` in sock5://proxy.corp"
        );
    }

    #[test]
    fn from_vars_fails_on_a_malformed_variable_without_its_credentials() {
        let values: [&'static [(&'static str, &'static str)]; 6] = [
            &[(
                "all_proxy",
                "htp://alice:hunter2@proxy.corp:3128/p?k=hunter2",
            )],
            &[("all_proxy", "http://alice:hunter2@proxy.corp:99999")],
            &[("all_proxy", "https://alice:hunter2@proxy.corp")],
            &[("all_proxy", "http://al%3Aice:hunter2@proxy.corp")],
            &[("all_proxy", "socks5://al%FFice:hunter2@proxy.corp")],
            &[("all_proxy", "alice:hunter2@proxy.corp:3128")],
        ];

        for set in values {
            let err = Proxy::from_vars(vars(set)).unwrap_err();
            let shown = format!("{} {err:?}", chain(&err));
            assert!(shown.starts_with("invalid all_proxy: "), "got {shown}");
            assert!(!shown.contains("hunter2"), "got {shown}");
            assert!(!shown.contains("alice"), "got {shown}");
        }
    }

    #[test]
    fn loopback_is_always_bypassed() {
        assert!(Proxy::bypasses("localhost"));
        assert!(Proxy::bypasses("127.0.0.1"));
        assert!(Proxy::bypasses("::1"));
        assert!(Proxy::bypasses("dev.localhost"));
    }
}
