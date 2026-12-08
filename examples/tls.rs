//! # Implicit TLS
//!
//! A TLS stream opened and used through `NetHostStd` directly, the way a
//! host answers a coroutine's requests.
//!
//! Run with: `HOST=imap.example.org PORT=993 cargo run --example tls`

use std::{env, error::Error};

use io_free::net::connect::{NetEndpoint, NetProfile};
use io_free_hosts::net::std::NetHostStd;

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let host = env::var("HOST")?;
    let port: u16 = env::var("PORT").unwrap_or_else(|_| "993".into()).parse()?;

    let mut net = NetHostStd::default();
    let endpoint = NetEndpoint::Tls {
        host,
        port,
        alpn: vec!["imap".into()],
    };
    let stream = net.connect(endpoint, NetProfile::default())?;
    let mut buf = [0u8; 4096];

    let n = net.read(stream, &mut buf, None)?;
    print!("{}", String::from_utf8_lossy(&buf[..n]));

    net.write(stream, b"a LOGOUT\r\n")?;

    let n = net.read(stream, &mut buf, None)?;
    print!("{}", String::from_utf8_lossy(&buf[..n]));

    net.close(stream)?;
    Ok(())
}
