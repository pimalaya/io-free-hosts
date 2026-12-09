//! # Notify rust
//!
//! [`NotifyRust`], the blocking notify module over notify-rust, for the
//! native notification centres of macOS and Windows. Elsewhere notify-rust
//! is a D-Bus client whose error tells no kind, so the module exists on
//! macOS and Windows only, `notify::dbus` and `notify::zbus` serving the
//! other desktops.

use io_free::{
    app::{self, Serve},
    buffer::HostBuffers,
    notify::{NotifySend, NotifySendError, NotifySendParams},
    pump::Answer,
    slot,
    vocab::Yields,
};
use log::{debug, trace};
use notify_rust::Notification;

/// Shows notifications through the platform's notification centre.
#[derive(Debug, Default)]
pub struct NotifyRust;

impl NotifyRust {
    /// Shows a notification of `summary` over `body`, under the
    /// platform's default application, playing the sound it names, as
    /// notify-rust passes it to the platform.
    ///
    /// notify-rust's error tells no kind, so no absence can be told: any
    /// failure is [`NotifySendError::Failed`]. On macOS notify-rust sends
    /// as its handle drops and keeps the error to itself.
    pub fn send(&mut self, params: NotifySendParams) -> Result<(), NotifySendError> {
        debug!("send desktop notification");
        trace!("summary: {}", params.summary);

        let mut notification = Notification::new();
        notification.summary(&params.summary).body(&params.body);

        if let Some(sound) = &params.sound_name {
            notification.sound_name(sound);
        }

        notification
            .show()
            .map(drop)
            .map_err(NotifySendError::failed)
    }
}

/// Built from nothing.
impl app::Module<'_> for NotifyRust {
    type Vocab = NotifySend;
    type View = ();

    fn new((): ()) -> Self {
        Self
    }
}

/// Serves [`NotifySend`] with [`NotifyRust::send`].
impl<V: Yields<NotifySend>> Serve<NotifySend, V> for NotifyRust {
    fn serve<B: HostBuffers>(&mut self, ask: NotifySendParams, answer: Answer<'_, V, B>) {
        answer.reply(V::reply(self.send(ask)));
    }
}

/// The module `app!` reads.
pub type Module<'a> = NotifyRust;

/// Its slot.
pub type Slot = slot::Notify;
