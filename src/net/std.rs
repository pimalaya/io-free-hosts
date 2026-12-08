//! # Net std
//!
//! [`NetHostStd`], the blocking host of io-free's network requests. Its
//! submodules split it by concern: connect, tls, datagram, and the sockets
//! with their timeouts (socket, transport).

mod connect;
mod datagram;
mod socket;
mod tls;
mod transport;

#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
use std::sync::Arc;
use std::{collections::BTreeMap, io, time::Duration};

use io_free::{
    buffer::HostBuffers,
    net::{
        Handle, NetClose, NetError, NetIo, NetRead, NetWrite, NetYield,
        connect::{NetConnect, NetConnectTo, NetProfile},
        tls::NetTlsUpgrade,
    },
    pump::Answer,
    vocab::Yields,
};
use log::debug;

use crate::{
    net::std::{
        datagram::NetDatagram,
        socket::{NetSocketWait, is_timeout, socket_timeout},
        tls::NetAccept,
        transport::NetTransport,
    },
    proxy::Proxy,
    tls::Tls,
};

/// The streams and datagram sockets of an application, each behind its
/// handle, with the settings they open with.
///
/// Failures reach the coroutine as [`NetError`], their source chain kept.
/// A socket operation interrupted by a signal, or not ready before its
/// deadline, runs again.
#[derive(Debug)]
pub struct NetHostStd {
    profiles: BTreeMap<NetProfile, NetSettings>,
    accept: Option<NetAccept>,
    streams: Vec<NetStream>,
    datagrams: Vec<NetDatagram>,
    next: u32,
    connect_timeout: Option<Duration>,
    write_timeout: Option<Duration>,
    read_timeout: Option<Duration>,
}

impl NetHostStd {
    /// Creates a host whose profile 0 connects through `proxy` and secures
    /// its streams with `tls`.
    pub fn new(tls: Tls, proxy: Proxy) -> Self {
        let mut host = Self {
            profiles: BTreeMap::new(),
            accept: None,
            streams: Vec::new(),
            datagrams: Vec::new(),
            next: 0,
            connect_timeout: None,
            write_timeout: None,
            read_timeout: None,
        };

        host.set_profile(NetProfile::default(), tls, proxy);
        host
    }

    /// Bounds each socket operation of opening a stream: the TCP connect to
    /// each resolved address, the proxy and the TLS handshakes.
    ///
    /// `None`, the default, waits for ever. The name resolution and the
    /// Unix-domain connect are never bounded: std offers no timeout there.
    pub fn set_connect_timeout(&mut self, timeout: Option<Duration>) {
        self.connect_timeout = timeout;
    }

    /// Bounds each socket write of [`Self::write`], and what a rustls
    /// session sends while reading.
    ///
    /// A write timing out drops its stream, having sent an unknown part.
    /// `None`, the default, waits for ever.
    pub fn set_write_timeout(&mut self, timeout: Option<Duration>) {
        self.write_timeout = timeout;
    }

    /// Bounds each socket read of a [`Self::read`] asking no timeout.
    ///
    /// The family's coroutines read with no timeout, so this is their read
    /// deadline. `None`, the default, waits for ever.
    pub fn set_read_timeout(&mut self, timeout: Option<Duration>) {
        self.read_timeout = timeout;
    }

    /// Sets the TLS and the proxy of `profile`.
    ///
    /// Open streams keep their profile. Under rustls the certificate files
    /// are read once per profile and ALPN list, again only after this.
    pub fn set_profile(&mut self, profile: NetProfile, tls: Tls, proxy: Proxy) {
        let settings = NetSettings {
            tls,
            proxy,
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            rustls: BTreeMap::new(),
        };

        self.profiles.insert(profile, settings);
    }

    /// Reads into `spare`, deciphering when the stream is secured.
    ///
    /// Each socket read waits `timeout` at most, else the host's read
    /// timeout. A zero timeout never blocks: it takes what a TLS session or
    /// the socket already holds, else answers [`NetError::TimedOut`].
    pub fn read(
        &mut self,
        handle: Handle,
        spare: &mut [u8],
        timeout: Option<Duration>,
    ) -> Result<usize, NetError> {
        let i = self.index(handle)?;
        let transport = &mut self.streams[i].transport;
        let timeout = timeout.or(self.read_timeout.map(socket_timeout));
        let write_timeout = self.write_timeout;

        let read = match timeout {
            Some(Duration::ZERO) => transport.read_now(spare),
            timeout => transport.read(spare, NetSocketWait::within(timeout), write_timeout),
        };

        let lost = matches!(transport, NetTransport::Broken);

        read.map_err(|err| match err.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock if timeout.is_some() || lost => {
                NetError::TimedOut
            }
            _ => NetError::failed(err),
        })
    }

    /// Writes `bytes` whole, ciphering when the stream is secured.
    pub fn write(&mut self, handle: Handle, bytes: &[u8]) -> Result<(), NetError> {
        let i = self.index(handle)?;
        let transport = &mut self.streams[i].transport;
        let timeout = self.write_timeout;

        match transport.write(bytes, NetSocketWait::within(timeout)) {
            Ok(()) => Ok(()),
            Err(err) if timeout.is_some() && is_timeout(&err) => {
                debug!("drop stream whose write timed out");
                *transport = NetTransport::Broken;
                Err(NetError::TimedOut)
            }
            Err(err) => Err(NetError::failed(err)),
        }
    }

    /// Closes a stream or a datagram socket.
    pub fn close(&mut self, handle: Handle) -> Result<(), NetError> {
        if let Some(i) = self.datagrams.iter().position(|d| d.handle == handle) {
            self.datagrams.swap_remove(i);
            return Ok(());
        }

        let i = self.index(handle)?;
        self.streams.swap_remove(i);
        Ok(())
    }

    /// Answers a request of io-free's network group, dropping a stream's
    /// read buffer on close.
    ///
    /// For a vocabulary entry `Net(group io_free::net_group)`, its arm is
    /// `Yield::Net(ask) => host.answer(ask, answer)`.
    pub fn answer<V: NetIo, B: HostBuffers>(
        &mut self,
        ask: NetYield,
        mut answer: Answer<'_, V, B>,
    ) {
        match ask {
            NetYield::Connect(NetConnectTo { endpoint, profile }) => {
                match self.connect(endpoint, profile) {
                    Ok(handle) => answer.reply(<V as Yields<NetConnect>>::reply(Ok(handle))),
                    Err(err) => answer.fail::<NetConnect>(err),
                }
            }
            NetYield::TlsUpgrade(params) => {
                match self.tls_upgrade(params.handle, &params.host, params.alpn) {
                    Ok(()) => answer.reply(<V as Yields<NetTlsUpgrade>>::reply(Ok(()))),
                    Err(err) => answer.fail::<NetTlsUpgrade>(err),
                }
            }
            NetYield::Read(params) => {
                let read = match answer.spare(params.handle) {
                    Ok(spare) => self.read(params.handle, spare, params.timeout),
                    Err(err) => Err(err.into()),
                };

                match read {
                    Ok(n) => answer.filled(params.handle, n),
                    Err(err) => answer.fail::<NetRead>(err),
                }
            }
            NetYield::Write(params) => {
                let written = self.write(params.handle, &params.bytes);
                answer.reply(<V as Yields<NetWrite>>::reply(written));
            }
            NetYield::Close(handle) => {
                let closed = self.close(handle);
                answer.buffers().remove(handle);
                answer.reply(<V as Yields<NetClose>>::reply(closed));
            }
        }
    }

    /// The next handle, streams and datagram sockets counting together.
    fn handle(&mut self) -> Handle {
        let handle = Handle(self.next);
        self.next += 1;
        handle
    }

    fn index(&self, handle: Handle) -> Result<usize, NetError> {
        let i = self.streams.iter().position(|s| s.handle == handle);
        let unknown = || io::Error::new(io::ErrorKind::NotFound, "Unknown stream");
        i.ok_or_else(|| NetError::failed(unknown()))
    }
}

impl Default for NetHostStd {
    /// A host whose profile 0 takes the default TLS and proxy.
    fn default() -> Self {
        Self::new(Tls::default(), Proxy::default())
    }
}

/// The settings of one profile, with the rustls configurations built for
/// it, one per ALPN list.
#[derive(Debug)]
struct NetSettings {
    #[cfg_attr(
        not(any(
            feature = "rustls-aws",
            feature = "rustls-ring",
            feature = "native-tls"
        )),
        expect(dead_code)
    )]
    tls: Tls,
    proxy: Proxy,
    #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
    rustls: BTreeMap<Vec<String>, Arc<rustls::ClientConfig>>,
}

/// A stream: its transport, the host it connected to (the only name an
/// upgrade may verify) and its profile.
#[derive(Debug)]
struct NetStream {
    handle: Handle,
    transport: NetTransport,
    host: String,
    profile: NetProfile,
}

/// The settings of `profile`, an unknown one failing.
fn settings(
    profiles: &mut BTreeMap<NetProfile, NetSettings>,
    profile: NetProfile,
) -> Result<&mut NetSettings, NetError> {
    profiles.get_mut(&profile).ok_or_else(|| {
        let err = format!("Unknown network profile {}", profile.0);
        NetError::failed(io::Error::new(io::ErrorKind::NotFound, err))
    })
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Write},
        net::{TcpListener, TcpStream},
    };

    use io_free::net::{Handle, connect::NetProfile};

    use crate::{
        net::std::{
            NetHostStd, NetStream,
            socket::{NetRawSocket, NetSocket, NetSocketWait},
            transport::NetTransport,
        },
        proxy::Proxy,
        tls::Tls,
    };

    /// A plain stream of `host` to a loopback peer, and the peer's end.
    fn plain_pair(host: &mut NetHostStd) -> TcpStream {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (peer, _) = listener.accept().unwrap();
        let raw = NetRawSocket::Tcp(socket);

        host.streams.push(NetStream {
            handle: Handle(0),
            transport: NetTransport::Plain(NetSocket::new(raw)),
            host: "localhost".into(),
            profile: NetProfile::default(),
        });

        peer
    }

    /// A stream whose blocking mode cannot be restored after a read keeps
    /// the bytes it read, and fails its next request.
    #[test]
    fn a_failed_restore_keeps_the_bytes_read() {
        let mut host = NetHostStd::new(Tls::default(), Proxy::None);
        let mut peer = plain_pair(&mut host);
        peer.write_all(b"hello").unwrap();

        let transport = &mut host.streams[0].transport;
        let lost = io::Error::other("lost");
        let read = transport.restored(Ok(5), Err(lost));

        assert_eq!(read.unwrap(), 5);
        assert!(matches!(transport, NetTransport::Broken));

        let mut buf = [0; 8];
        let err = transport
            .read(&mut buf, NetSocketWait::Forever, None)
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotConnected);
    }

    /// Under rustls, a record the session sends while reading (the
    /// ClientHello here) waits the write timeout at most: a peer reading
    /// nothing fails the read within it, and the stream is dropped.
    #[cfg(feature = "rustls-ring")]
    #[test]
    fn a_write_made_by_a_tls_read_waits_the_write_timeout_at_most() {
        use std::{
            sync::{Arc, mpsc},
            thread,
            time::Duration,
        };

        use io_free::net::NetError;
        use rustls::{ClientConfig, ClientConnection, RootCertStore};

        let _ = rustls::crypto::ring::default_provider().install_default();
        let config = ClientConfig::builder()
            .with_root_certificates(RootCertStore::empty())
            .with_no_client_auth();
        let name = "localhost".try_into().unwrap();
        let session = ClientConnection::new(Arc::new(config), name).unwrap();
        assert!(session.wants_write());

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut peer, _) = listener.accept().unwrap();

        socket.set_nonblocking(true).unwrap();

        let mut full_rounds = 0;

        while full_rounds < 5 {
            let mut wrote = false;

            for size in [64 * 1024, 1] {
                loop {
                    match socket.write(&vec![0; size]) {
                        Ok(_) => wrote = true,
                        Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
                        Err(err) => panic!("{err}"),
                    }
                }
            }

            full_rounds = if wrote { 0 } else { full_rounds + 1 };
            thread::sleep(Duration::from_millis(20));
        }

        socket.set_nonblocking(false).unwrap();
        peer.write_all(&[0x15, 0x03, 0x03, 0x00, 0x02, 0x01, 0x5a])
            .unwrap();

        let socket = NetSocket::new(NetRawSocket::Tcp(socket));
        let mut host = NetHostStd::new(Tls::default(), Proxy::None);
        host.set_write_timeout(Some(Duration::from_millis(100)));
        host.streams.push(NetStream {
            handle: Handle(0),
            transport: NetTransport::Rustls(socket, Box::new(session.into())),
            host: "localhost".into(),
            profile: NetProfile::default(),
        });

        let (done, reads) = mpsc::channel();

        thread::spawn(move || {
            let mut buf = [0u8; 8];
            let first = host.read(Handle(0), &mut buf, None);
            let next = host.read(Handle(0), &mut buf, None);
            let _ = done.send((first, next));
        });

        let reads = reads.recv_timeout(Duration::from_secs(5));
        let (first, next) = reads.expect("the read still blocks on its write");
        assert!(matches!(first, Err(NetError::TimedOut)), "{first:?}");
        assert!(matches!(next, Err(NetError::Failed(_))), "{next:?}");
        drop(peer);
    }
}
