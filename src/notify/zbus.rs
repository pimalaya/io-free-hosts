//! # Notify zbus
//!
//! [`NotifyZbus`], the notify module over zbus, for blocking catalogues
//! (`app!`, through zbus's blocking connection) and asynchronous ones
//! (`app_async!`). zbus runs its own executor, so any runtime takes it.

use std::{collections::HashMap, env, time::Duration};

use io_free::{
    app::{self, Serve, ServeAsync},
    buffer::HostBuffers,
    notify::{NotifySend, NotifySendError, NotifySendParams},
    pump::Answer,
    slot,
    vocab::Yields,
};
use log::{debug, trace};
use zbus::{Connection, DBusError, Error, blocking, connection::Builder, zvariant::Value};

/// How long the notification service may take to answer.
const NOTIFY_TIMEOUT: Duration = Duration::from_secs(5);

/// The errors of a session bus where no notification service answers.
const NOTIFY_UNAVAILABLE: [&str; 4] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.NoReply",
    "org.freedesktop.DBus.Error.Spawn.ServiceNotFound",
];

/// Shows notifications through the session bus, connected at the first.
///
/// A session bus that cannot be reached is tried again at the next. A
/// catalogue uses one of the two connections, never both.
#[derive(Debug, Default)]
pub struct NotifyZbus {
    blocking: Option<blocking::Connection>,
    connection: Option<Connection>,
}

impl NotifyZbus {
    /// Shows a notification of `summary` over `body`, named after the
    /// running program, blocking.
    pub fn send(&mut self, params: NotifySendParams) -> Result<(), NotifySendError> {
        debug!("send desktop notification");
        trace!("summary: {}", params.summary);

        let connection = match &mut self.blocking {
            Some(connection) => connection,
            connection => {
                let new = blocking::connection::Builder::session()
                    .map(|builder| builder.method_timeout(NOTIFY_TIMEOUT))
                    .and_then(|builder| builder.build());

                match new {
                    Ok(new) => connection.insert(new),
                    Err(err) => return Err(no_bus(err)),
                }
            }
        };

        let app = app_name();
        let hints = HashMap::<&str, Value>::new();
        let body = notify_body(&app, &params, &hints);

        let sent = connection.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &body,
        );

        sent.map(drop).map_err(failed)
    }

    /// Shows a notification as [`Self::send`] does, asynchronously.
    pub async fn send_async(&mut self, params: NotifySendParams) -> Result<(), NotifySendError> {
        debug!("send desktop notification");
        trace!("summary: {}", params.summary);

        let connection = match &mut self.connection {
            Some(connection) => connection,
            connection => {
                let new = match Builder::session() {
                    Ok(builder) => builder.method_timeout(NOTIFY_TIMEOUT).build().await,
                    Err(err) => Err(err),
                };

                match new {
                    Ok(new) => connection.insert(new),
                    Err(err) => return Err(no_bus(err)),
                }
            }
        };

        let app = app_name();
        let hints = HashMap::<&str, Value>::new();
        let body = notify_body(&app, &params, &hints);

        let sent = connection
            .call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &body,
            )
            .await;

        sent.map(drop).map_err(failed)
    }
}

/// Built from nothing, connected at the first notification.
impl app::Module<'_> for NotifyZbus {
    type Vocab = NotifySend;
    type View = ();

    fn new((): ()) -> Self {
        Self::default()
    }
}

/// Serves [`NotifySend`] with [`NotifyZbus::send`].
impl<V: Yields<NotifySend>> Serve<NotifySend, V> for NotifyZbus {
    fn serve<B: HostBuffers>(&mut self, ask: NotifySendParams, answer: Answer<'_, V, B>) {
        answer.reply(V::reply(self.send(ask)));
    }
}

/// Serves [`NotifySend`] with [`NotifyZbus::send_async`].
impl<V: Yields<NotifySend>> ServeAsync<NotifySend, V> for NotifyZbus {
    async fn serve<B: HostBuffers>(&mut self, ask: NotifySendParams, answer: Answer<'_, V, B>) {
        let sent = self.send_async(ask).await;
        answer.reply(V::reply(sent));
    }
}

/// The module `app!` and `app_async!` read.
pub type Module<'a> = NotifyZbus;

/// Its slot.
pub type Slot = slot::Notify;

/// The arguments of `Notify`: no icon, action or hint, the service's own
/// expiry.
type NotifyBody<'b> = (
    &'b str,
    u32,
    &'b str,
    &'b str,
    &'b str,
    Vec<&'b str>,
    &'b HashMap<&'b str, Value<'b>>,
    i32,
);

/// The arguments of `Notify` for `params`, from `app`.
fn notify_body<'b>(
    app: &'b str,
    params: &'b NotifySendParams,
    hints: &'b HashMap<&'b str, Value<'b>>,
) -> NotifyBody<'b> {
    (
        app,
        0,
        "",
        &params.summary,
        &params.body,
        Vec::new(),
        hints,
        -1,
    )
}

/// A session bus that cannot be reached: no service answers.
fn no_bus(err: Error) -> NotifySendError {
    debug!("no session bus: {err}");
    NotifySendError::Unavailable
}

/// A call that failed, [`NotifySendError::Unavailable`] when no
/// notification service answered.
fn failed(err: Error) -> NotifySendError {
    let unavailable = match &err {
        Error::MethodError(name, _, _) => NOTIFY_UNAVAILABLE.contains(&name.as_str()),
        Error::FDO(err) => NOTIFY_UNAVAILABLE.contains(&err.name().as_str()),
        _ => false,
    };

    if unavailable {
        debug!("no notification service: {err}");
        return NotifySendError::Unavailable;
    }

    NotifySendError::failed(err)
}

/// The file name of the running program, the application's name to the
/// notification service.
fn app_name() -> String {
    let exe = env::current_exe().ok();
    let name = exe.as_deref().and_then(|exe| exe.file_stem());
    name.map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
