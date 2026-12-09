//! # Env std
//!
//! [`EnvHostStd`], the blocking env module of an application's catalogue,
//! reading the process's environment.

use std::env;

use io_free::{
    app::{self, Serve},
    buffer::HostBuffers,
    env::EnvGet,
    pump::Answer,
    slot,
    vocab::Yields,
};
use log::trace;

/// Reads the environment variables of the process.
#[derive(Clone, Copy, Debug, Default)]
pub struct EnvHostStd;

impl EnvHostStd {
    /// The value of `name`, `None` when unset or not valid Unicode.
    pub fn get(&self, name: &str) -> Option<String> {
        trace!("read environment variable {name}");
        env::var(name).ok()
    }
}

/// Built from nothing.
impl app::Module<'_> for EnvHostStd {
    type Vocab = EnvGet;
    type View = ();

    fn new((): ()) -> Self {
        Self
    }
}

/// Serves [`EnvGet`] with [`EnvHostStd::get`].
impl<V: Yields<EnvGet>> Serve<EnvGet, V> for EnvHostStd {
    fn serve<B: HostBuffers>(&mut self, name: String, answer: Answer<'_, V, B>) {
        answer.reply(V::reply(self.get(&name)));
    }
}

/// The module `app!` reads.
pub type Module<'a> = EnvHostStd;

/// Its slot.
pub type Slot = slot::Env;
