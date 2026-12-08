//! # Net
//!
//! Hosts answering io-free's network requests: streams (TCP, Unix-domain,
//! TLS) and datagram sockets. Their settings live in [`crate::tls`] and
//! [`crate::proxy`].

#[cfg(feature = "std")]
pub mod std;
