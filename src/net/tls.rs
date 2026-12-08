//! # Net TLS
//!
//! The TLS answers of [`NetHost`]: securing a plain TCP stream in place as
//! the client of the handshake ([`NetHost::tls_upgrade`], also run by the
//! connect of a TLS endpoint) or as its server ([`NetHost::tls_accept`]),
//! with the provider the [`crate::tls`] options pick.

#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
use std::{collections::BTreeMap, sync::Arc};
use std::{io, mem, time::Duration};

use io_free::{
    buffer::HostBuffers,
    net::{
        Handle, NetError,
        tls::{NetTlsAccept, NetTlsAcceptParams},
    },
    pump::Answer,
    vocab::Yields,
};
use log::{debug, trace};

use crate::{
    net::{
        NetHost, NetSettings, settings,
        socket::{NetRawSocket, NetSocket, socket_timeout},
        transport::NetTransport,
    },
    tls::TlsAccept,
};

impl NetHost {
    /// Sets the certificate the host presents when it accepts TLS on a
    /// stream ([`NetHost::tls_accept`]), dropping the configurations built
    /// from the one before.
    ///
    /// `None`, the default, refuses every accept. Under Rustls the files
    /// `accept` names are read at the first accept offering an ALPN list,
    /// then kept: a file changed on disk is read again only once this is
    /// set again.
    pub fn set_tls_accept(&mut self, accept: Option<TlsAccept>) {
        self.accept = accept.map(|tls| NetAccept {
            tls,
            #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
            rustls: BTreeMap::new(),
        });
    }

    /// Secures a plain stream in place as the client of the handshake,
    /// keeping its handle, with the TLS of the profile it was opened with.
    ///
    /// Only the host the stream connected to is verified. Bytes the
    /// coroutine left unread are refused before this is asked, so none
    /// can be taken for TLS. The connect timeout bounds the handshake
    /// ([`NetHost::set_connect_timeout`]).
    pub fn tls_upgrade(
        &mut self,
        handle: Handle,
        host: &str,
        alpn: Vec<String>,
    ) -> Result<(), NetError> {
        let i = self.index(handle)?;
        let timeout = self.connect_timeout.map(socket_timeout);
        let stream = &mut self.streams[i];
        let settings = settings(&mut self.profiles, stream.profile)?;

        if stream.host != host {
            let err = format!(
                "TLS upgrade names {host}, stream connected to {}",
                stream.host
            );
            let err = io::Error::new(io::ErrorKind::InvalidInput, err);
            return Err(NetError::failed(err));
        }

        debug!("upgrade stream to tls");
        trace!("host: {host}");

        match mem::replace(&mut stream.transport, NetTransport::Broken) {
            NetTransport::Plain(socket) if matches!(socket.raw, NetRawSocket::Tcp(_)) => {
                stream.transport = secure(settings, socket, host, alpn, timeout)?;
                Ok(())
            }
            transport => {
                stream.transport = transport;
                Err(not_plain_tcp())
            }
        }
    }

    /// Secures a plain stream in place as the server of the handshake,
    /// keeping its handle, presenting the certificate of
    /// [`NetHost::set_tls_accept`] and accepting `alpn`.
    ///
    /// Fails before touching the stream when the host holds no
    /// certificate. Bytes the coroutine left unread are refused before
    /// this is asked, so none can be taken for TLS. The connect timeout
    /// bounds the handshake ([`NetHost::set_connect_timeout`]).
    pub fn tls_accept(&mut self, handle: Handle, alpn: Vec<String>) -> Result<(), NetError> {
        let i = self.index(handle)?;
        let timeout = self.connect_timeout.map(socket_timeout);

        let Some(accept) = &mut self.accept else {
            let err = "No server certificate to accept TLS with: see NetHost::set_tls_accept";
            let err = io::Error::new(io::ErrorKind::Unsupported, err);
            return Err(NetError::failed(err));
        };

        let stream = &mut self.streams[i];

        debug!("accept tls on stream");

        match mem::replace(&mut stream.transport, NetTransport::Broken) {
            NetTransport::Plain(socket) if matches!(socket.raw, NetRawSocket::Tcp(_)) => {
                stream.transport = accept_tls(accept, socket, alpn, timeout)?;
                Ok(())
            }
            transport => {
                stream.transport = transport;
                Err(not_plain_tcp())
            }
        }
    }

    /// Answers a [`NetTlsAccept`] with [`NetHost::tls_accept`].
    ///
    /// For a vocabulary entry `TlsAccept(NetTlsAccept)`, its arm is
    /// `Yield::TlsAccept(params) => host.answer_tls_accept(params, answer)`.
    pub fn answer_tls_accept<V: Yields<NetTlsAccept>, B: HostBuffers>(
        &mut self,
        params: NetTlsAcceptParams,
        answer: Answer<'_, V, B>,
    ) {
        match self.tls_accept(params.handle, params.alpn) {
            Ok(()) => answer.reply(V::reply(Ok(()))),
            Err(err) => answer.fail::<NetTlsAccept>(err),
        }
    }
}

#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
impl NetSettings {
    /// The rustls configuration of the profile offering `alpn`: built by
    /// the first handshake asking it, then shared by the next ones.
    pub(super) fn rustls_config(
        &mut self,
        alpn: Vec<String>,
    ) -> Result<Arc<rustls::ClientConfig>, NetError> {
        if let Some(config) = self.rustls.get(&alpn) {
            return Ok(config.clone());
        }

        let mut tls = self.tls.clone();
        tls.rustls.alpn = alpn.clone();

        let config = crate::tls::rustls_config(&tls).map_err(NetError::failed)?;
        let config = Arc::new(config);
        self.rustls.insert(alpn, config.clone());

        Ok(config)
    }
}

/// The certificate a host presents when it accepts TLS, with the rustls
/// configurations its accepts built, one per ALPN list.
#[derive(Debug)]
pub(super) struct NetAccept {
    #[cfg_attr(
        not(any(
            feature = "rustls-aws",
            feature = "rustls-ring",
            feature = "native-tls"
        )),
        expect(dead_code)
    )]
    tls: TlsAccept,
    #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
    rustls: BTreeMap<Vec<String>, Arc<rustls::ServerConfig>>,
}

#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
impl NetAccept {
    /// The rustls configuration accepting `alpn`: built by the first
    /// accept asking it, then shared by the next ones.
    fn rustls_config(&mut self, alpn: &[String]) -> Result<Arc<rustls::ServerConfig>, NetError> {
        if let Some(config) = self.rustls.get(alpn) {
            return Ok(config.clone());
        }

        let config = crate::tls::rustls_server_config(&self.tls, alpn).map_err(NetError::failed)?;
        let config = Arc::new(config);
        self.rustls.insert(alpn.to_vec(), config.clone());

        Ok(config)
    }
}

/// Runs a client handshake for `host` over `socket` with the provider
/// the TLS of `settings` picks, offering `alpn`.
///
/// With a `timeout`, each socket read and write of the handshake waits
/// that long at most, a handshake timing out answering
/// [`NetError::TimedOut`]; with none, they wait as long as the peer takes.
/// The socket keeps either as its read and write timeouts.
#[cfg(any(
    feature = "rustls-aws",
    feature = "rustls-ring",
    feature = "native-tls"
))]
pub(super) fn secure(
    settings: &mut NetSettings,
    socket: NetSocket,
    host: &str,
    alpn: Vec<String>,
    timeout: Option<Duration>,
) -> Result<NetTransport, NetError> {
    use crate::{
        net::socket::NetSocketWait,
        tls::{self, TlsProvider},
    };

    let mut socket = socket;
    let wait = NetSocketWait::within(timeout);
    socket.wait(wait).map_err(NetError::failed)?;

    match tls::tls_provider(settings.tls.provider.as_ref()).map_err(NetError::failed)? {
        #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
        TlsProvider::Rustls => {
            use rustls::{ClientConnection, pki_types::ServerName};

            let config = settings.rustls_config(alpn)?;
            let name = ServerName::try_from(host.to_owned()).map_err(NetError::failed)?;
            let session = ClientConnection::new(config, name).map_err(NetError::failed)?;

            rustls_handshake(socket, session.into(), timeout)
        }

        #[cfg(feature = "native-tls")]
        TlsProvider::NativeTls => {
            let alpn: Vec<&str> = alpn.iter().map(String::as_str).collect();
            let connector = tls::native_tls_builder(&settings.tls)
                .map_err(NetError::failed)?
                .request_alpns(&alpn)
                .build()
                .map_err(NetError::failed)?;
            let session = connector.connect(host, socket);
            let session = session.map_err(|err| native_tls_failed(err, timeout))?;

            debug!("tls stream connected");
            Ok(NetTransport::NativeTls(session))
        }

        #[allow(unreachable_patterns)]
        _ => unreachable!(),
    }
}

/// Refuses a TLS request when no provider is compiled in.
#[cfg(not(feature = "rustls-aws"))]
#[cfg(not(feature = "rustls-ring"))]
#[cfg(not(feature = "native-tls"))]
pub(super) fn secure(
    _: &mut NetSettings,
    _: NetSocket,
    _: &str,
    _: Vec<String>,
    _: Option<Duration>,
) -> Result<NetTransport, NetError> {
    Err(missing_provider())
}

/// Runs a server handshake over `socket` with the provider `accept` picks,
/// accepting `alpn`, under `timeout` as [`secure`] does.
#[cfg(any(
    feature = "rustls-aws",
    feature = "rustls-ring",
    feature = "native-tls"
))]
fn accept_tls(
    accept: &mut NetAccept,
    socket: NetSocket,
    alpn: Vec<String>,
    timeout: Option<Duration>,
) -> Result<NetTransport, NetError> {
    use crate::{
        net::socket::NetSocketWait,
        tls::{self, TlsProvider},
    };

    let mut socket = socket;
    let wait = NetSocketWait::within(timeout);
    socket.wait(wait).map_err(NetError::failed)?;

    match tls::tls_provider(accept.tls.provider.as_ref()).map_err(NetError::failed)? {
        #[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
        TlsProvider::Rustls => {
            use rustls::ServerConnection;

            let config = accept.rustls_config(&alpn)?;
            let session = ServerConnection::new(config).map_err(NetError::failed)?;

            rustls_handshake(socket, session.into(), timeout)
        }

        #[cfg(feature = "native-tls")]
        TlsProvider::NativeTls => {
            let acceptor = tls::native_tls_acceptor(&accept.tls, &alpn);
            let acceptor = acceptor.map_err(NetError::failed)?;
            let session = acceptor.accept(socket);
            let session = session.map_err(|err| native_tls_failed(err, timeout))?;

            debug!("tls stream accepted");
            Ok(NetTransport::NativeTls(session))
        }

        #[allow(unreachable_patterns)]
        _ => unreachable!(),
    }
}

/// Refuses a TLS accept when no provider is compiled in.
#[cfg(not(feature = "rustls-aws"))]
#[cfg(not(feature = "rustls-ring"))]
#[cfg(not(feature = "native-tls"))]
fn accept_tls(
    _: &mut NetAccept,
    _: NetSocket,
    _: Vec<String>,
    _: Option<Duration>,
) -> Result<NetTransport, NetError> {
    Err(missing_provider())
}

/// Runs the handshake of `session` over `socket` to its end, each step
/// waiting `timeout` anew.
#[cfg(any(feature = "rustls-aws", feature = "rustls-ring"))]
fn rustls_handshake(
    socket: NetSocket,
    session: rustls::Connection,
    timeout: Option<Duration>,
) -> Result<NetTransport, NetError> {
    use crate::net::socket::NetSocketWait;

    let mut socket = socket;
    let mut session = session;
    let wait = NetSocketWait::within(timeout);

    while session.is_handshaking() {
        let step = wait.restarted().retry(|wait| {
            socket.wait(wait)?;
            session.complete_io(&mut socket)
        });

        step.map_err(|err| handshake_failed(err, timeout))?;
    }

    debug!("tls stream secured");
    Ok(NetTransport::Rustls(socket, Box::new(session)))
}

/// The answer to a handshake whose socket operation failed with `err`: a
/// timeout passing under `timeout` is [`NetError::TimedOut`].
#[cfg(any(
    feature = "rustls-aws",
    feature = "rustls-ring",
    feature = "native-tls"
))]
fn handshake_failed(err: io::Error, timeout: Option<Duration>) -> NetError {
    use crate::net::socket::is_timeout;

    match timeout {
        Some(_) if is_timeout(&err) => NetError::TimedOut,
        _ => NetError::failed(err),
    }
}

/// The answer to a Native TLS handshake failing with `err`, a timeout
/// passing under `timeout` at any depth being [`NetError::TimedOut`].
#[cfg(feature = "native-tls")]
fn native_tls_failed(
    err: native_tls::HandshakeError<NetSocket>,
    timeout: Option<Duration>,
) -> NetError {
    use std::error::Error;

    use native_tls::HandshakeError;

    use crate::net::socket::is_timeout;

    match err {
        HandshakeError::Failure(err) if timeout.is_some() => {
            let mut source = err.source();

            while let Some(cause) = source {
                if cause.downcast_ref::<io::Error>().is_some_and(is_timeout) {
                    return NetError::TimedOut;
                }

                source = cause.source();
            }

            NetError::failed(err)
        }
        HandshakeError::Failure(err) => NetError::failed(err),
        HandshakeError::WouldBlock(_) => {
            handshake_failed(io::Error::from(io::ErrorKind::WouldBlock), timeout)
        }
    }
}

/// The refusal of a handshake on a stream that is not plain TCP.
fn not_plain_tcp() -> NetError {
    let err = "Only a plain TCP stream can be secured with TLS";
    NetError::failed(io::Error::new(io::ErrorKind::InvalidInput, err))
}

/// The refusal of a handshake when no TLS provider is compiled in.
#[cfg(not(feature = "rustls-aws"))]
#[cfg(not(feature = "rustls-ring"))]
#[cfg(not(feature = "native-tls"))]
fn missing_provider() -> NetError {
    let features = "`rustls-aws`, `rustls-ring` or `native-tls`";
    NetError::failed(crate::tls::TlsError::MissingFeature(features))
}

#[cfg(all(test, feature = "rustls-ring"))]
mod tests {
    use std::sync::Arc;

    use io_free::net::connect::NetProfile;

    use crate::{
        net::{NetHost, settings},
        proxy::Proxy,
        tls::Tls,
    };

    /// Two handshakes of one profile offering the same ALPN list share
    /// one rustls configuration, another list or the profile set again
    /// taking its own.
    #[test]
    fn the_handshakes_of_a_profile_share_one_rustls_configuration() {
        let profile = NetProfile::default();
        let mut host = NetHost::new(Tls::default(), Proxy::None);

        let settings_of = |host: &mut NetHost, alpn: &str| {
            let settings = settings(&mut host.profiles, profile).unwrap();
            settings.rustls_config(vec![alpn.into()]).unwrap()
        };

        let first = settings_of(&mut host, "imap");
        let next = settings_of(&mut host, "imap");
        let other = settings_of(&mut host, "smtp");
        assert!(Arc::ptr_eq(&first, &next));
        assert!(!Arc::ptr_eq(&first, &other));
        assert_eq!(other.alpn_protocols, [b"smtp".to_vec()]);

        host.set_profile(profile, Tls::default(), Proxy::None);
        let reset = settings_of(&mut host, "imap");
        assert!(!Arc::ptr_eq(&first, &reset));
    }
}
