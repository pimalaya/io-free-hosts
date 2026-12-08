//! # Proxy env
//!
//! The resolution of [`Proxy::System`] from the environment.

use std::{env, ffi::OsString};

use crate::proxy::{Proxy, error::ProxyError};

impl Proxy {
    /// The proxy of the environment for `target_host`, with a label naming
    /// its source for the logs.
    pub(super) fn from_env(target_host: &str) -> Result<(Self, &'static str), ProxyError> {
        if Self::bypasses(target_host) {
            return Ok((Self::None, "no_proxy"));
        }

        Self::from_vars(|name| env::var_os(name))
    }

    /// The proxy the first set of `all_proxy`, `ALL_PROXY`, `https_proxy`
    /// and `HTTPS_PROXY` names, `var` reading each, with the variable name.
    ///
    /// An empty value is unset. The first variable set is the only one
    /// read: a value that is not a proxy URL fails, naming the variable,
    /// so a typo never bypasses the proxy asked for.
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

    /// Whether `host` goes direct: loopback always, and any `no_proxy`
    /// entry (suffix match, or `*`).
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

    /// The variable `lower`, else its uppercase spelling, an empty value
    /// being unset.
    fn env_var(lower: &str) -> Option<String> {
        let non_empty = |v: String| if v.is_empty() { None } else { Some(v) };
        env::var(lower)
            .ok()
            .and_then(non_empty)
            .or_else(|| env::var(lower.to_uppercase()).ok().and_then(non_empty))
    }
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
