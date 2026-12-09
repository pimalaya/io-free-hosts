//! # Random
//!
//! [`RandomHost`], the random module of an application's catalogue,
//! blocking or asynchronous, answering io-free's [`RandomBytes`] from the
//! operating system's secure source. It needs no runtime.

use getrandom::fill;
use io_free::{
    app::{self, Serve, ServeAsync},
    buffer::HostBuffers,
    pump::Answer,
    random::{RandomBytes, RandomError},
    slot,
    vocab::Yields,
};
use log::trace;

/// Draws the random bytes an application's coroutines ask for.
#[derive(Clone, Copy, Debug, Default)]
pub struct RandomHost;

impl RandomHost {
    /// Draws exactly `len` bytes.
    fn bytes(&self, len: usize) -> Result<Vec<u8>, RandomError> {
        trace!("draw {len} random bytes");

        let mut bytes = vec![0; len];
        fill(&mut bytes).map_err(RandomError::failed)?;

        Ok(bytes)
    }
}

/// Built from nothing.
impl app::Module<'_> for RandomHost {
    type Vocab = RandomBytes;
    type View = ();

    fn new((): ()) -> Self {
        Self
    }
}

/// Serves [`RandomBytes`], a failing source being [`RandomError::Failed`]:
/// no weaker source is tried.
impl<V: Yields<RandomBytes>> Serve<RandomBytes, V> for RandomHost {
    fn serve<B: HostBuffers>(&mut self, len: usize, answer: Answer<'_, V, B>) {
        answer.reply(V::reply(self.bytes(len)));
    }
}

/// Serves [`RandomBytes`] as [`Serve`] does: the operating system's source
/// answers at once, so any runtime takes it.
impl<V: Yields<RandomBytes>> ServeAsync<RandomBytes, V> for RandomHost {
    async fn serve<B: HostBuffers>(&mut self, len: usize, answer: Answer<'_, V, B>) {
        answer.reply(V::reply(self.bytes(len)));
    }
}

/// The module `app!` and `app_async!` read.
pub type Module<'a> = RandomHost;

/// Its slot.
pub type Slot = slot::Random;
