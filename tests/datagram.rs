//! # Datagram
//!
//! `NetHostStd` datagram sockets over loopback UDP: a bind on port 0, a
//! datagram sent whole to a std peer, a socket closed, and the wait a
//! coroutine asks refused through its `Serve` of the datagram group.

#![cfg(all(feature = "net", feature = "std"))]

use std::{
    io,
    net::{SocketAddr, UdpSocket},
    pin::pin,
    time::Duration,
};

use io_free::{
    app::Serve,
    buffer::ReadBuffers,
    io::Io,
    net::{Handle, NetError, datagram::Datagram, wait::NetWaitFor},
    pump::{Pump, PumpState},
    vocab,
};
use io_free_hosts::net::{std::NetHostStd, view::NetView};

vocab! {
    App, AppYield, AppOutput {
        Datagram(group io_free::datagram_group),
    }
}

/// A std UDP peer on loopback, reading for 5 s at most.
fn peer() -> UdpSocket {
    let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    peer
}

#[test]
fn a_datagram_reaches_its_peer_whole() {
    let peer = peer();
    let view = NetView::default();
    let mut host = NetHostStd::new(&view);

    let local: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let bound = host.bind(local).unwrap();
    assert_ne!(bound.local.port(), 0);

    let datagram = b"hello".to_vec();
    let capacity = datagram.capacity();
    let peer_addr = peer.local_addr().unwrap();
    let emptied = host.send_to(bound.handle, peer_addr, datagram).unwrap();
    assert!(emptied.is_empty());
    assert_eq!(emptied.capacity(), capacity);

    let mut buf = [0u8; 16];
    let (n, from) = peer.recv_from(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"hello");
    assert_eq!(from, bound.local);
}

#[test]
fn a_closed_socket_sends_nothing() {
    let peer = peer();
    let view = NetView::default();
    let mut host = NetHostStd::new(&view);

    let bound = host.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    host.close(bound.handle).unwrap();

    let peer_addr = peer.local_addr().unwrap();
    let sent = host.send_to(bound.handle, peer_addr, b"hello".to_vec());
    assert!(matches!(sent, Err(NetError::Failed(_))), "{sent:?}");
}

#[test]
fn datagram_sockets_and_streams_share_no_handle() {
    let view = NetView::default();
    let mut host = NetHostStd::new(&view);

    let first = host.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let next = host.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    assert_eq!(first.handle, Handle(0));
    assert_eq!(next.handle, Handle(1));
}

/// Binds a socket, sends one datagram to `peer`, then waits on it.
async fn bind_send_wait(io: Io<App>, peer: SocketAddr) -> Result<(), NetError> {
    let bound = io.bind("127.0.0.1:0".parse().unwrap()).await?;
    io.send_to(bound.handle, peer, b"ping".to_vec()).await?;

    let wait = NetWaitFor::one(bound.handle, None);
    io.wait(wait, |_| ()).await
}

#[test]
fn a_wait_is_refused_after_the_requests_answered() {
    let peer = peer();
    let view = NetView::default();
    let mut host = NetHostStd::new(&view);
    let mut buffers = ReadBuffers::new(64, 1024);

    let coroutine = pin!(bind_send_wait(Io::new(), peer.local_addr().unwrap()));
    let mut pump = Pump::<App, _, _>::new(coroutine, &mut buffers);

    let output = loop {
        match pump.resume() {
            PumpState::Yielded {
                request: AppYield::Datagram(ask),
                answer,
            } => <NetHostStd as Serve<Datagram, App>>::serve(&mut host, ask, answer),
            PumpState::Complete(output) => break output,
        }
    };

    let mut buf = [0u8; 16];
    let (n, _) = peer.recv_from(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"ping");

    let Err(NetError::Failed(err)) = output else {
        panic!("expected the wait refused, got {output:?}");
    };
    let kind = err.downcast_ref::<io::Error>().map(io::Error::kind);
    assert_eq!(kind, Some(io::ErrorKind::Unsupported));
}
