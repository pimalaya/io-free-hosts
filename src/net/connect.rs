//! # Net connect
//!
//! [`net_connect`], the coroutine answering a library's `NetConnect` as the
//! [`NetView`] says: it decides the route, then asks a plain host to open
//! the streams. Runtime-free, so every net module runs it as its front.

use std::io;

use io_free::{
    env::EnvGet,
    io::Io,
    net::{
        Handle, NetError, NetOpenIo,
        connect::{NetConnectTo, NetEndpoint, NetProfile},
    },
    vocab::Yields,
};
use io_socks::{
    rfc1928::{
        address::Socks5Address,
        connect::{Socks5ConnectError, socks5_connect},
    },
    rfc1929::Socks5Credentials,
};
use log::{debug, trace};

use crate::net::{
    proxy::{NetProxy, NetProxyError, NetProxyServer, net_proxy_bypass},
    view::NetView,
};

/// The variables naming the system's proxy, read in turn until one is set.
const NET_PROXY_VARS: [&str; 2] = ["all_proxy", "ALL_PROXY"];

/// The variables naming the hosts the system's proxy is bypassed for.
const NET_NO_PROXY_VARS: [&str; 2] = ["no_proxy", "NO_PROXY"];

/// Opens a connection to `to` as `view` says, its handle positioned at the
/// target's first byte.
///
/// A Unix-domain endpoint and a profile without proxy open the endpoint
/// itself. Through a SOCKS5 proxy, it opens the proxy, runs the handshake,
/// then upgrades an implicit TLS endpoint to TLS with its ALPN, verified
/// against the target's name; any failure closes the proxy's stream. A
/// profile the view lacks fails before anything is asked.
///
/// Bounded by [`NetOpenIo`], never by `NetConnect`: the coroutine fronting
/// a connect cannot ask one.
pub async fn net_connect<V>(io: Io<V>, view: &NetView, to: NetConnectTo) -> Result<Handle, NetError>
where
    V: NetOpenIo + Yields<EnvGet>,
{
    let Some(profile) = view.profiles.get(&to.profile) else {
        return Err(unknown_profile(to.profile));
    };

    let (host, port) = match &to.endpoint {
        NetEndpoint::Tcp { host, port } | NetEndpoint::Tls { host, port, .. } => (host, *port),
        NetEndpoint::Unix(_) => return io.open(to.endpoint, to.profile).await,
    };

    let system;
    let proxy = match &profile.proxy {
        NetProxy::System => {
            system = net_proxy_system(io, host).await.map_err(NetError::failed)?;
            &system
        }
        proxy => proxy,
    };

    match proxy {
        NetProxy::None | NetProxy::System => {
            debug!("connect directly");
            trace!("host: {host}");
            trace!("port: {port}");

            io.open(to.endpoint, to.profile).await
        }
        NetProxy::Socks5(server) => net_connect_socks5(io, server, to).await,
        NetProxy::Http(_) => Err(NetError::failed(NetProxyError::HttpUnsupported)),
    }
}

/// Opens `to` through the SOCKS5 proxy `server`.
async fn net_connect_socks5<V>(
    io: Io<V>,
    server: &NetProxyServer,
    to: NetConnectTo,
) -> Result<Handle, NetError>
where
    V: NetOpenIo,
{
    let (host, port, alpn) = match to.endpoint {
        NetEndpoint::Tcp { host, port } => (host, port, None),
        NetEndpoint::Tls { host, port, alpn } => (host, port, Some(alpn)),
        endpoint @ NetEndpoint::Unix(_) => return io.open(endpoint, to.profile).await,
    };

    let literal = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'));
    let target = Socks5Address::new(literal.unwrap_or(&host), port);
    let target = target.map_err(|err| NetError::failed(NetProxyError::Socks5Target(err)))?;

    let credentials = match &server.credentials {
        None => None,
        Some(credentials) => {
            let credentials = Socks5Credentials::new(&credentials.user, credentials.pass.clone());
            let err = |err| NetError::failed(NetProxyError::Socks5Credentials(err));
            Some(credentials.map_err(err)?)
        }
    };

    debug!("connect through socks5 proxy");
    trace!("proxy host: {}", server.host);
    trace!("proxy port: {}", server.port);
    trace!("host: {host}");
    trace!("port: {port}");

    let proxy = NetEndpoint::Tcp {
        host: server.host.clone(),
        port: server.port,
    };

    let handle = io.open(proxy, to.profile).await?;
    let tunnel = socks5_connect(io, handle, &target, credentials.as_ref()).await;

    if let Err(err) = tunnel {
        let _ = io.close(handle).await;

        return Err(match err {
            Socks5ConnectError::Net(err @ (NetError::TimedOut | NetError::Interrupted)) => err,
            source => NetError::failed(NetProxyError::Socks5Handshake { host, port, source }),
        });
    }

    if let Some(alpn) = alpn
        && let Err(err) = io.tls_upgrade(handle, host, alpn).await
    {
        let _ = io.close(handle).await;
        return Err(err);
    }

    Ok(handle)
}

/// The proxy the environment names for `host`: direct when bypassed (see
/// [`net_proxy_bypass`]), else the first set of [`NET_PROXY_VARS`].
///
/// An empty value is unset. The first variable set is the only one read: a
/// value that is not a proxy URL fails, naming the variable, so a typo
/// never bypasses the proxy asked for.
async fn net_proxy_system<V>(io: Io<V>, host: &str) -> Result<NetProxy, NetProxyError>
where
    V: Yields<EnvGet>,
{
    if net_proxy_bypass(host, None) {
        debug!("bypass system proxy for loopback");
        return Ok(NetProxy::None);
    }

    let no_proxy = net_env_first(io, NET_NO_PROXY_VARS).await;

    if let Some((name, no_proxy)) = &no_proxy
        && net_proxy_bypass(host, Some(no_proxy))
    {
        debug!("bypass system proxy as {name} says");
        return Ok(NetProxy::None);
    }

    let Some((name, raw)) = net_env_first(io, NET_PROXY_VARS).await else {
        return Ok(NetProxy::None);
    };

    trace!("read system proxy from {name}");

    NetProxy::from_url(&raw).map_err(|err| NetProxyError::Var {
        name,
        source: Box::new(err),
    })
}

/// The first of `names` set to a value that is not empty, with its name.
async fn net_env_first<V, const N: usize>(
    io: Io<V>,
    names: [&'static str; N],
) -> Option<(&'static str, String)>
where
    V: Yields<EnvGet>,
{
    for name in names {
        if let Some(value) = io.env_get(name.into()).await
            && !value.is_empty()
        {
            return Some((name, value));
        }
    }

    None
}

/// The error of a connection naming a profile the view lacks.
fn unknown_profile(profile: NetProfile) -> NetError {
    let err = format!("Unknown network profile {}", profile.0);
    NetError::failed(io::Error::new(io::ErrorKind::NotFound, err))
}
