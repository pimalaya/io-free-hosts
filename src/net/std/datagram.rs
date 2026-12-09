//! # Net std datagram
//!
//! The datagram answers of [`NetHostStd`] over std's [`UdpSocket`].
//!
//! [`NetWait`] is refused: std's blocking sockets cannot watch several
//! handles against a deadline without a poller, which this crate does not
//! carry.

use std::{
    io,
    net::{SocketAddr, UdpSocket},
};

use io_free::{
    app::Serve,
    buffer::HostBuffers,
    net::{
        Handle, NetError,
        datagram::{Datagram, DatagramIo, DatagramYield, NetBind, NetBindData, NetSendTo},
        wait::NetWait,
    },
    pump::Answer,
    vocab::Yields,
};
use log::{debug, trace};

use crate::net::std::NetHostStd;

impl NetHostStd<'_> {
    /// Binds a UDP socket on `local`, giving its handle and the address
    /// bound (the port the system picked for port 0).
    pub fn bind(&mut self, local: SocketAddr) -> Result<NetBindData, NetError> {
        debug!("bind datagram socket");
        trace!("local: {local}");

        let socket = UdpSocket::bind(local).map_err(NetError::failed)?;
        let local = socket.local_addr().map_err(NetError::failed)?;
        let handle = self.handle();

        self.datagrams.push(NetDatagram { handle, socket });

        Ok(NetBindData { handle, local })
    }

    /// Sends `datagram` whole to `peer`, handing the buffer back emptied.
    pub fn send_to(
        &mut self,
        handle: Handle,
        peer: SocketAddr,
        datagram: Vec<u8>,
    ) -> Result<Vec<u8>, NetError> {
        let Some(bound) = self.datagrams.iter().find(|d| d.handle == handle) else {
            let err = io::Error::new(io::ErrorKind::NotFound, "Unknown datagram socket");
            return Err(NetError::failed(err));
        };

        let mut datagram = datagram;
        let n = bound
            .socket
            .send_to(&datagram, peer)
            .map_err(NetError::failed)?;

        if n != datagram.len() {
            let err = format!("Datagram sent in part: {n} of {} bytes", datagram.len());
            let err = io::Error::new(io::ErrorKind::WriteZero, err);
            return Err(NetError::failed(err));
        }

        datagram.clear();
        Ok(datagram)
    }
}

/// Serves io-free's datagram group, refusing [`NetWait`].
///
/// For a hand-written pump: no catalogue module fills the datagram slot,
/// whose sockets a `NetClose` of the net slot closes, so both slots would
/// need one host.
impl<V: DatagramIo> Serve<Datagram, V> for NetHostStd<'_> {
    fn serve<B: HostBuffers>(&mut self, ask: DatagramYield, answer: Answer<'_, V, B>) {
        match ask {
            DatagramYield::Bind(local) => {
                answer.reply(<V as Yields<NetBind>>::reply(self.bind(local)));
            }
            DatagramYield::SendTo(params) => {
                let sent = self.send_to(params.handle, params.peer, params.datagram);
                answer.reply(<V as Yields<NetSendTo>>::reply(sent));
            }
            DatagramYield::Wait(_) => {
                let err = "NetHostStd answers no wait: std sockets have no poller";
                let err = io::Error::new(io::ErrorKind::Unsupported, err);
                answer.fail::<NetWait>(NetError::failed(err));
            }
        }
    }
}

/// A bound UDP socket behind its handle.
#[derive(Debug)]
pub(super) struct NetDatagram {
    pub(super) handle: Handle,
    socket: UdpSocket,
}
