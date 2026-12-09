//! # STARTTLS
//!
//! A plain stream secured in place under its handle, as a protocol
//! coroutine asks once the server accepted its upgrade command (SMTP's
//! here), run on an `app!` catalogue.
//!
//! Run with: `HOST=smtp.example.org PORT=587 cargo run --example starttls`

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
    let port: u16 = env::var("PORT").unwrap_or_else(|_| "587".into()).parse()?;

    let view = NetView::default();
    let mut app = App::new(&Config(Arc::new(view)));

    for reply in app.run(|io| starttls(io, host, port))? {
        print!("{reply}");
    }

    Ok(())
}

/// Greets the server, upgrades to TLS, greets it again and quits; gives
/// each reply.
async fn starttls<V: NetIo>(io: Io<V>, host: String, port: u16) -> Result<Vec<String>, NetError> {
    let endpoint = NetEndpoint::Tcp {
        host: host.clone(),
        port,
    };

    let stream = io.connect(endpoint, NetProfile::default()).await?;
    let ehlo = format!("EHLO {host}\r\n");
    let mut replies = vec![reply(io, stream).await?];

    io.write(stream, &[ehlo.as_bytes()]).await?;
    replies.push(reply(io, stream).await?);
    io.write(stream, &[b"STARTTLS\r\n"]).await?;
    replies.push(reply(io, stream).await?);

    io.tls_upgrade(stream, host, Vec::new()).await?;

    io.write(stream, &[ehlo.as_bytes()]).await?;
    replies.push(reply(io, stream).await?);
    io.write(stream, &[b"QUIT\r\n"]).await?;
    io.close(stream).await?;

    Ok(replies)
}

/// Reads one SMTP reply of `stream`, its lines up to the one whose code is
/// followed by a space.
async fn reply<V: NetIo>(io: Io<V>, stream: Handle) -> Result<String, NetError> {
    io.read_until(stream, |mut view| {
        let data = view.data();
        let mut start = 0;

        while let Some(end) = data[start..].iter().position(|byte| *byte == b'\n') {
            let end = start + end + 1;

            if data.get(start + 3) == Some(&b' ') {
                let reply = String::from_utf8_lossy(&data[..end]).into_owned();
                view.consume(end);
                return Some(reply);
            }

            start = end;
        }

        None
    })
    .await
}
