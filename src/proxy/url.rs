//! # Proxy URL
//!
//! [`Proxy::from_url`], and the redaction of a proxy URL to its scheme,
//! host and port.

use io_proxy::{http::connect::HttpCredentials, socks::v5::auth::Socks5Credentials};
use percent_encoding::percent_decode_str;
use secrecy::SecretString;
use url::Url;

use crate::proxy::{Proxy, ProxyAuth, error::ProxyError};

impl Proxy {
    /// Parses a proxy URL such as `socks5://user:pass@host:1080` or
    /// `http://proxy.corp:3128`.
    ///
    /// `socks5`, `socks5h` and `socks` give [`Self::Socks5`], `http` gives
    /// [`Self::Http`]. `https` is refused: TLS to the proxy is not spoken.
    /// The credentials are percent-decoded, and refused when they could
    /// never authenticate.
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
}

/// The scheme, host and port of `url`, all an error or a log shows of a
/// proxy URL: the rest may hold credentials.
///
/// Without a host the scheme shows only when it is a proxy one: a value
/// without `scheme://` parses with its username as scheme.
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

/// The port `raw` names, if any, `url` being its parse.
///
/// The parser drops a port equal to the scheme's default, so `raw` tells
/// an explicit `http://proxy:80` from a bare `http://proxy`.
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
