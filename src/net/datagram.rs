//! # Net datagram
//!
//! The datagram answers of [`NetHost`]: binding a UDP socket and sending
//! from it with std's [`UdpSocket`].
//!
//! The wait io-free receives datagrams through ([`NetWait`]) is refused:
//! it watches several handles at once against a deadline on the host's
//! clock and wakes on a notification of the application, which std's
//! blocking sockets cannot do without a poller this crate does not carry.

use std::{
    io,
    net::{SocketAddr, UdpSocket},
};

use io_free::{
    buffer::HostBuffers,
    net::{
        Handle, NetError,
        datagram::{DatagramIo, DatagramYield, NetBind, NetBindData, NetSendTo},
        wait::NetWait,
    },
    pump::Answer,
    vocab::Yields,
};
use log::{debug, trace};

use crate::net::NetHost;

impl NetHost {
    /// Binds a UDP socket on `local`, giving its handle and the address
    /// bound, with the port the system picked for port 0.
    ///
    /// Datagram sockets share the handles of streams: none is given twice.
    pub fn bind(&mut self, local: SocketAddr) -> Result<NetBindData, NetError> {
        debug!("bind datagram socket");
        trace!("local: {local}");

        let socket = UdpSocket::bind(local).map_err(NetError::failed)?;
        let local = socket.local_addr().map_err(NetError::failed)?;
        let handle = self.handle();

        self.datagrams.push(NetDatagram { handle, socket });

        Ok(NetBindData { handle, local })
    }

    /// Sends `datagram` to `peer` from the socket `handle`, whole or not at
    /// all, handing the buffer back emptied.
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

    /// Answers one request of io-free's datagram group with the method
    /// matching it, refusing [`NetWait`].
    ///
    /// For a vocabulary embedding the group as `Datagram(group
    /// io_free::datagram_group)`, its arm is `Yield::Datagram(ask) =>
    /// host.answer_datagram(ask, answer)`.
    pub fn answer_datagram<V: DatagramIo, B: HostBuffers>(
        &mut self,
        ask: DatagramYield,
        answer: Answer<'_, V, B>,
    ) {
        match ask {
            DatagramYield::Bind(local) => {
                answer.reply(<V as Yields<NetBind>>::reply(self.bind(local)));
            }
            DatagramYield::SendTo(params) => {
                let sent = self.send_to(params.handle, params.peer, params.datagram);
                answer.reply(<V as Yields<NetSendTo>>::reply(sent));
            }
            DatagramYield::Wait(_) => {
                let err = "NetHost answers no wait: std sockets have no poller";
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
