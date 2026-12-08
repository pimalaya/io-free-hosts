//! # Random
//!
//! [`RandomHost`], the host of io-free's [`RandomBytes`], drawing from the
//! operating system's secure source. It needs no runtime.

use getrandom::fill;
use io_free::{
    buffer::HostBuffers,
    pump::Answer,
    random::{RandomBytes, RandomError},
    vocab::Yields,
};
use log::trace;

/// Draws the random bytes an application's coroutines ask for.
#[derive(Clone, Copy, Debug, Default)]
pub struct RandomHost;

impl RandomHost {
    /// Answers a [`RandomBytes`] of `len` bytes, a failing source being
    /// [`RandomError::Failed`]: no weaker source is tried.
    ///
    /// For a vocabulary entry `Random(RandomBytes)`, its arm is
    /// `Yield::Random(len) => host.answer_bytes(len, answer)`.
    pub fn answer_bytes<V: Yields<RandomBytes>, B: HostBuffers>(
        &self,
        len: usize,
        answer: Answer<'_, V, B>,
    ) {
        answer.reply(V::reply(self.bytes(len)));
    }

    /// Draws exactly `len` bytes.
    fn bytes(&self, len: usize) -> Result<Vec<u8>, RandomError> {
        trace!("draw {len} random bytes");

        let mut bytes = vec![0; len];
        fill(&mut bytes).map_err(RandomError::failed)?;

        Ok(bytes)
    }
}
