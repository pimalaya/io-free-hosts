//! # Proxy
//!
//! A TLS stream opened through the proxy `PROXY` names (`socks5://`,
//! `socks5h://`, `socks://` or `http://`, credentials optional), else
//! through the one the environment names.
//!
//! Run with:
//! `HOST=imap.example.org PORT=993 PROXY=socks5://127.0.0.1:1080 cargo run --example proxy`

use std::{env, error::Error};

use io_free::net::connect::{NetEndpoint, NetProfile};
use io_free_hosts::{net::std::NetHostStd, proxy::Proxy, tls::Tls};

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let host = env::var("HOST")?;
    let port: u16 = env::var("PORT").unwrap_or_else(|_| "993".into()).parse()?;

    let proxy = match env::var("PROXY") {
        Ok(url) => Proxy::from_url(&url)?,
        Err(_) => Proxy::System,
    };

    let mut net = NetHostStd::new(Tls::default(), proxy);
    let endpoint = NetEndpoint::Tls {
        host,
        port,
        alpn: Vec::new(),
    };
    let stream = net.connect(endpoint, NetProfile::default())?;

    let mut buf = [0u8; 4096];
    let n = net.read(stream, &mut buf, None)?;
    print!("{}", String::from_utf8_lossy(&buf[..n]));

    net.close(stream)?;
    Ok(())
}
