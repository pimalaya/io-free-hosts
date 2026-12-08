//! # Time std
//!
//! [`TimeHostStd`], the blocking host of io-free's [`TimeNow`] and
//! [`TimeSleep`]: a monotonic clock, and sleeps another thread may
//! interrupt.
//!
//! [`TimeNow`]: io_free::time::TimeNow
//! [`TimeSleep`]: io_free::time::TimeSleep

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use io_free::{
    buffer::HostBuffers,
    pump::Answer,
    time::{TimeInterrupted, TimeNow, TimeSleep},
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

    /// Answers a [`TimeNow`] with [`Self::now`].
    ///
    /// For a vocabulary entry `Now(TimeNow)`, its arm is `Yield::Now(()) =>
    /// host.answer_now(answer)`.
    pub fn answer_now<V: Yields<TimeNow>, B: HostBuffers>(&self, answer: Answer<'_, V, B>) {
        answer.reply(V::reply(self.now()));
    }

    /// Answers a [`TimeSleep`] of `duration` with [`Self::sleep`].
    ///
    /// For a vocabulary entry `Sleep(TimeSleep)`, its arm is
    /// `Yield::Sleep(duration) => host.answer_sleep(duration, answer)`.
    pub fn answer_sleep<V: Yields<TimeSleep>, B: HostBuffers>(
        &self,
        duration: Duration,
        answer: Answer<'_, V, B>,
    ) {
        answer.reply(V::reply(self.sleep(duration)));
    }
}

impl Default for TimeHostStd {
    fn default() -> Self {
        Self::new()
    }
}
