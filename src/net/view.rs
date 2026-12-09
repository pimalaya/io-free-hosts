//! # Net view
//!
//! [`NetView`], the network settings an application projects its
//! configuration onto: what the net modules of every runtime are built
//! from. Each [`NetProfile`] names its TLS and its proxy
//! ([`crate::net::proxy`]); the deadlines hold for every profile.

use std::{collections::BTreeMap, time::Duration};

use io_free::net::connect::NetProfile;

use crate::{
    net::proxy::NetProxy,
    tls::{Tls, TlsAccept},
};

/// The network settings of an application.
///
/// The default holds profile 0 alone, with the default TLS and the system's
/// proxy, and no deadline.
#[derive(Clone, Debug)]
pub struct NetView {
    /// The settings of each profile: a connection naming another fails.
    pub profiles: BTreeMap<NetProfile, NetProfileView>,
    /// Bounds each socket operation of opening a stream: the TCP connect
    /// to each address and the TLS handshake. `None` waits for ever.
    pub connect_timeout: Option<Duration>,
    /// Bounds each socket read of a read asking no timeout. `None` waits
    /// for ever.
    pub read_timeout: Option<Duration>,
    /// Bounds each socket write; a write timing out drops its stream.
    /// `None` waits for ever.
    pub write_timeout: Option<Duration>,
    /// The certificate presented when accepting TLS as the server, `None`
    /// refusing every accept.
    pub tls_accept: Option<TlsAccept>,
}

impl Default for NetView {
    fn default() -> Self {
        Self {
            profiles: BTreeMap::from([(NetProfile::default(), NetProfileView::default())]),
            connect_timeout: None,
            read_timeout: None,
            write_timeout: None,
            tls_accept: None,
        }
    }
}

/// A configuration that is the view alone builds an `App` itself.
impl AsRef<NetView> for NetView {
    fn as_ref(&self) -> &NetView {
        self
    }
}

/// The settings of one profile.
#[derive(Clone, Debug, Default)]
pub struct NetProfileView {
    /// How its streams are secured.
    pub tls: Tls,
    /// How its connections reach their endpoint.
    pub proxy: NetProxy,
}
