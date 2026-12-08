//! # Proxy
//!
//! `Proxy::from_url` over the URLs a user writes, and `Proxy::connect`
//! against a fake proxy on loopback: the target it is asked for, and a
//! stream ending mid-handshake.

#![cfg(all(feature = "net", feature = "std"))]

use std::{
    error::Error,
    io::{Read, Write},
    net::{Ipv6Addr, Shutdown, TcpListener},
    thread::{self, JoinHandle},
    time::Duration,
};

use io_free_hosts::proxy::{Proxy, error::ProxyError};
use io_proxy::{
    client::ProxyClientError, http::connect::HttpConnectError,
    socks::v5::connect::Socks5ConnectError,
};
use secrecy::ExposeSecret;

/// The message of `err` followed by those of its sources, each after a
/// colon.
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

/// Serves one connection as a proxy answering `reply` then closing its
/// side, and hands back what the client wrote.
fn fake_proxy(reply: &'static [u8]) -> (u16, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    let proxy = thread::spawn(move || {
        let (mut tcp, _) = listener.accept().unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        tcp.write_all(reply).unwrap();
        tcp.shutdown(Shutdown::Write).unwrap();

        let mut written = Vec::new();
        let _ = tcp.read_to_end(&mut written);
        written
    });

    (port, proxy)
}

#[test]
fn from_url_parses_socks5_with_auth() {
    let proxy = Proxy::from_url("socks5://alice:secret@10.0.0.1:1080").unwrap();
    match proxy {
        Proxy::Socks5 { host, port, auth } => {
            assert_eq!(host, "10.0.0.1");
            assert_eq!(port, 1080);
            let auth = auth.unwrap();
            assert_eq!(auth.user, "alice");
            assert_eq!(auth.pass.expose_secret(), "secret");
        }
        other => panic!("expected socks5, got {other:?}"),
    }
}

#[test]
fn from_url_percent_decodes_credentials() {
    let proxy = Proxy::from_url("socks5://al%40ice:p%3Ass@host").unwrap();
    let Proxy::Socks5 { auth, .. } = proxy else {
        panic!("expected socks5, got {proxy:?}");
    };
    let auth = auth.unwrap();
    assert_eq!(auth.user, "al@ice");
    assert_eq!(auth.pass.expose_secret(), "p:ss");

    let proxy = Proxy::from_url("http://al%C3%AFce:p%20ss@host").unwrap();
    let Proxy::Http { auth, .. } = proxy else {
        panic!("expected http, got {proxy:?}");
    };
    let auth = auth.unwrap();
    assert_eq!(auth.user, "al\u{ef}ce");
    assert_eq!(auth.pass.expose_secret(), "p ss");
}

#[test]
fn from_url_refuses_credentials_that_cannot_authenticate() {
    let err = Proxy::from_url("socks5://al%FFice:hunter2@proxy.corp").unwrap_err();
    assert_eq!(
        chain(&err),
        "proxy url socks5://proxy.corp has a username that is not UTF-8"
    );

    let err = Proxy::from_url("socks5://alice:hunt%FFer2@proxy.corp").unwrap_err();
    assert_eq!(
        chain(&err),
        "proxy url socks5://proxy.corp has a password that is not UTF-8"
    );

    let err = Proxy::from_url("socks5://alice@proxy.corp:1080").unwrap_err();
    assert_eq!(
        chain(&err),
        "proxy url socks5://proxy.corp:1080 has invalid SOCKS5 credentials: \
         SOCKS5 password empty (min 1 byte)"
    );

    let err = Proxy::from_url("http://al%3Aice:hunter2@proxy.corp").unwrap_err();
    assert_eq!(
        chain(&err),
        "proxy url http://proxy.corp has a username holding a colon, which \
         Basic authentication cannot carry"
    );
}

#[test]
fn from_url_takes_http_user_without_password() {
    let proxy = Proxy::from_url("http://alice@proxy.corp").unwrap();
    let Proxy::Http { auth, .. } = proxy else {
        panic!("expected http, got {proxy:?}");
    };
    let auth = auth.unwrap();
    assert_eq!(auth.user, "alice");
    assert_eq!(auth.pass.expose_secret(), "");
}

#[test]
fn from_url_defaults_http_port_and_no_auth() {
    let proxy = Proxy::from_url("http://proxy.corp").unwrap();
    match proxy {
        Proxy::Http { host, port, auth } => {
            assert_eq!(host, "proxy.corp");
            assert_eq!(port, 8080);
            assert!(auth.is_none());
        }
        other => panic!("expected http, got {other:?}"),
    }
}

/// The URL parser drops a port equal to its scheme's default: an explicit
/// `:80` still names port 80, never the 8080 of no port.
#[test]
fn from_url_keeps_an_explicit_default_port() {
    for raw in [
        "http://proxy.corp:80",
        "http://alice:secret@proxy.corp:80/",
        "http://[::1]:80",
    ] {
        let proxy = Proxy::from_url(raw).unwrap();
        assert!(
            matches!(proxy, Proxy::Http { port: 80, .. }),
            "{raw}: {proxy:?}"
        );
    }

    let proxy = Proxy::from_url("http://[::1]").unwrap();
    assert!(matches!(proxy, Proxy::Http { port: 8080, .. }), "{proxy:?}");
    let proxy = Proxy::from_url("http://proxy.corp:/").unwrap();
    assert!(matches!(proxy, Proxy::Http { port: 8080, .. }), "{proxy:?}");
}

#[test]
fn from_url_refuses_https_scheme() {
    for raw in ["https://proxy:3128", "https://alice:hunter2@proxy:3128"] {
        let err = Proxy::from_url(raw).unwrap_err();
        assert_eq!(
            chain(&err),
            "proxy url https://proxy:3128 asks for TLS to the proxy, which is not \
             supported: a proxy speaking plain HTTP is named `http://`"
        );
    }
}

#[test]
fn from_url_rejects_unknown_scheme() {
    let err = Proxy::from_url("ftp://proxy.corp:21").unwrap_err();
    assert!(matches!(err, ProxyError::UrlScheme { .. }), "{err:?}");
}

#[test]
fn from_url_errors_show_scheme_host_and_port_only() {
    let err = Proxy::from_url("htp://alice:hunter2@proxy.corp:3128/p?k=v").unwrap_err();
    assert_eq!(
        chain(&err),
        "unsupported proxy scheme `htp` in htp://proxy.corp:3128"
    );

    let err = Proxy::from_url("socks5:alice:hunter2@proxy.corp").unwrap_err();
    assert_eq!(chain(&err), "proxy url socks5: has no host");

    let err = Proxy::from_url("http://alice:hunter2@proxy.corp:99999").unwrap_err();
    assert!(!chain(&err).contains("hunter2"), "got {}", chain(&err));
}

#[test]
fn connect_sends_bracketed_ipv6_target_to_socks5_as_address() {
    let (port, proxy) = fake_proxy(&[0x05, 0x00, 0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);

    let socks5 = Proxy::Socks5 {
        host: "127.0.0.1".into(),
        port,
        auth: None,
    };
    drop(socks5.connect("[2001:db8::1]", 993).unwrap());

    let mut request = vec![0x05, 0x01, 0x00, 0x04];
    request.extend_from_slice(&"2001:db8::1".parse::<Ipv6Addr>().unwrap().octets());
    request.extend_from_slice(&993u16.to_be_bytes());

    assert_eq!(proxy.join().unwrap()[3..], request);
}

#[test]
fn connect_fails_when_socks5_stream_ends_during_handshake() {
    let (port, _) = fake_proxy(&[0x05, 0x00, 0x05, 0x00, 0x00, 0x01]);

    let socks5 = Proxy::Socks5 {
        host: "127.0.0.1".into(),
        port,
        auth: None,
    };
    let err = socks5.connect("imap.example.org", 993).unwrap_err();

    assert_eq!(err.to_string(), "socks5 handshake to imap.example.org:993");
    assert!(
        matches!(
            err,
            ProxyError::Socks5Handshake {
                source: ProxyClientError::Socks5(Socks5ConnectError::Eof),
                ..
            }
        ),
        "got {err:?}"
    );
}

#[test]
fn connect_fails_when_http_stream_ends_during_handshake() {
    let (port, _) = fake_proxy(b"HTTP/1.1 200 Connection established\r\n");

    let http = Proxy::Http {
        host: "127.0.0.1".into(),
        port,
        auth: None,
    };
    let err = http.connect("imap.example.org", 993).unwrap_err();

    assert_eq!(err.to_string(), "http connect to imap.example.org:993");
    assert!(
        matches!(
            err,
            ProxyError::HttpHandshake {
                source: ProxyClientError::Http(HttpConnectError::Eof),
                ..
            }
        ),
        "got {err:?}"
    );
}

#[test]
fn connect_refuses_invalid_http_target_before_writing() {
    let (port, proxy) = fake_proxy(b"");

    let http = Proxy::Http {
        host: "127.0.0.1".into(),
        port,
        auth: None,
    };
    let err = http.connect("h\r\nX-Injected: 1", 993).unwrap_err();

    assert!(
        chain(&err).ends_with("invalid target host"),
        "got {}",
        chain(&err)
    );
    assert_eq!(proxy.join().unwrap(), b"");
}
