//! # Net
//!
//! The net modules of an application's catalogue and what they share: the
//! settings they are built from ([`view`]), the proxies ([`proxy`]) and the
//! coroutine deciding each connection's route ([`connect`]). The blocking
//! module is [`std`](mod@std).

pub mod connect;
pub mod proxy;
#[cfg(feature = "std")]
pub mod std;
pub mod view;
