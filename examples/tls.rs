//! # Implicit TLS
//!
//! A coroutine opening a TLS stream on an `app!` catalogue: the net module
//! decides the route (through `ALL_PROXY` when set), the host performs it.
//!
//! Run with: `HOST=imap.example.org PORT=993 cargo run --example tls`

use std::{env, error::Error, sync::Arc};

use io_free::{
    io::Io,
    net::{
        Handle, NetError, NetIo,
        connect::{NetEndpoint, NetProfile},
    },
    run::Run,
};
use io_free_hosts::net::view::NetView;

io_free::app! {
    net: io_free_hosts::net::std;
    env: io_free_hosts::env::std;
}

/// The application's configuration: the net view alone, shared with the
/// net module.
struct Config(Arc<NetView>);

impl AsRef<Arc<NetView>> for Config {
    fn as_ref(&self) -> &Arc<NetView> {
        &self.0
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let host = env::var("HOST")?;
    let port: u16 = env::var("PORT").unwrap_or_else(|_| "993".into()).parse()?;

    let view = NetView::default();
    let mut app = App::new(&Config(Arc::new(view)));
    let (greeting, bye) = app.run(|io| logout(io, host, port))?;

    print!("{greeting}{bye}");
    Ok(())
}

/// Reads the IMAP greeting, logs out, and reads the server's reply.
async fn logout<V: NetIo>(
    io: Io<V>,
    host: String,
    port: u16,
) -> Result<(String, String), NetError> {
    let endpoint = NetEndpoint::Tls {
        host,
        port,
        alpn: vec!["imap".into()],
    };

    let stream = io.connect(endpoint, NetProfile::default()).await?;
    let greeting = line(io, stream).await?;
    io.write(stream, &[b"a LOGOUT\r\n"]).await?;
    let bye = line(io, stream).await?;
    io.close(stream).await?;

    Ok((greeting, bye))
}

/// Reads one line of `stream`, its CRLF kept.
async fn line<V: NetIo>(io: Io<V>, stream: Handle) -> Result<String, NetError> {
    io.read_until(stream, |mut view| {
        let end = view.data().iter().position(|byte| *byte == b'\n')? + 1;
        let line = String::from_utf8_lossy(&view.data()[..end]).into_owned();
        view.consume(end);
        Some(line)
    })
    .await
}
