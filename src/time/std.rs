//! # Time std
//!
//! [`TimeHostStd`], the blocking time module of an application's catalogue:
//! a monotonic clock, and sleeps another thread may interrupt. An
//! application wanting them interruptible replaces the module its `App`
//! built with one of [`TimeHostStd::interruptible`].

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use io_free::{
    app::{self, Serve},
    buffer::HostBuffers,
    pump::Answer,
    slot,
    time::{Time, TimeInterrupted, TimeIo, TimeNow, TimeSleep, TimeYield},
    vocab::Yields,
};
use log::trace;

/// The shortest step between two looks at the interruption flag.
const TIME_MIN_POLL: Duration = Duration::from_millis(1);

/// The clock and the sleeps of an application's coroutines.
#[derive(Clone, Debug)]
pub struct TimeHostStd {
    origin: Instant,
    interrupt: Option<(Arc<AtomicBool>, Duration)>,
}

impl TimeHostStd {
    /// Creates a host whose clock starts now.
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            interrupt: None,
        }
    }

    /// Creates a host whose sleeps stop at [`TimeInterrupted`] once `flag`
    /// is raised, looked at every `poll` (1 ms at least).
    pub fn interruptible(flag: Arc<AtomicBool>, poll: Duration) -> Self {
        Self {
            origin: Instant::now(),
            interrupt: Some((flag, poll.max(TIME_MIN_POLL))),
        }
    }

    /// The time since this host was created, on a monotonic clock.
    pub fn now(&self) -> Duration {
        self.origin.elapsed()
    }

    /// Sleeps `duration`, unless the interruption flag is raised.
    ///
    /// Any duration is taken, [`Duration::MAX`] included. An interruptible
    /// sleep steps to a deadline, so the oversleep of each step never adds
    /// up.
    pub fn sleep(&self, duration: Duration) -> Result<(), TimeInterrupted> {
        trace!("sleep {duration:?}");

        let Some((flag, poll)) = &self.interrupt else {
            thread::sleep(duration);
            return Ok(());
        };

        let deadline = Instant::now().checked_add(duration);
        let mut left = duration;

        loop {
            if flag.load(Ordering::SeqCst) {
                trace!("sleep interrupted");
                return Err(TimeInterrupted);
            }

            if let Some(deadline) = deadline {
                left = deadline.saturating_duration_since(Instant::now());
            }

            if left.is_zero() {
                return Ok(());
            }

            let step = left.min(*poll);
            thread::sleep(step);

            if deadline.is_none() {
                left -= step;
            }
        }
    }
}

impl Default for TimeHostStd {
    fn default() -> Self {
        Self::new()
    }
}

/// Built from nothing, its clock starting then, its sleeps uninterruptible.
impl app::Module<'_> for TimeHostStd {
    type Vocab = Time;
    type View = ();

    fn new((): ()) -> Self {
        Self::new()
    }
}

/// Serves io-free's time group with [`TimeHostStd::now`] and
/// [`TimeHostStd::sleep`].
impl<V: TimeIo> Serve<Time, V> for TimeHostStd {
    fn serve<B: HostBuffers>(&mut self, ask: TimeYield, answer: Answer<'_, V, B>) {
        match ask {
            TimeYield::Now(()) => answer.reply(<V as Yields<TimeNow>>::reply(self.now())),
            TimeYield::Sleep(duration) => {
                answer.reply(<V as Yields<TimeSleep>>::reply(self.sleep(duration)));
            }
        }
    }
}

/// The module `app!` reads.
pub type Module<'a> = TimeHostStd;

/// Its slot.
pub type Slot = slot::Time;
