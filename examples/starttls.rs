//! # STARTTLS
//!
//! A plain stream secured in place under its handle, as a protocol
//! coroutine asks once the server accepted its upgrade command (SMTP's
//! here).
//!
//! Run with: `HOST=smtp.example.org PORT=587 cargo run --example starttls`

use std::{env, error::Error};

use io_free::net::{
    Handle,
    connect::{NetEndpoint, NetProfile},
};
use io_free_hosts::net::std::NetHostStd;

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let host = env::var("HOST")?;
    let port: u16 = env::var("PORT").unwrap_or_else(|_| "587".into()).parse()?;

    let mut net = NetHostStd::default();
    let endpoint = NetEndpoint::Tcp {
        host: host.clone(),
        port,
    };
    let stream = net.connect(endpoint, NetProfile::default())?;

    print_reply(&mut net, stream)?;
    net.write(stream, format!("EHLO {host}\r\n").as_bytes())?;
    print_reply(&mut net, stream)?;
    net.write(stream, b"STARTTLS\r\n")?;
    print_reply(&mut net, stream)?;

    net.tls_upgrade(stream, &host, Vec::new())?;

    net.write(stream, format!("EHLO {host}\r\n").as_bytes())?;
    print_reply(&mut net, stream)?;
    net.write(stream, b"QUIT\r\n")?;

    net.close(stream)?;
    Ok(())
}

/// Prints what one read of `stream` gives.
fn print_reply(net: &mut NetHostStd, stream: Handle) -> Result<(), Box<dyn Error>> {
    let mut buf = [0u8; 4096];
    let n = net.read(stream, &mut buf, None)?;
    print!("{}", String::from_utf8_lossy(&buf[..n]));
    Ok(())
}
