//! Port of Symfony\Component\Notifier\Bridge\JoliNotif\JoliNotifTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/joli-notif-notifier JoliNotifTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{DesktopMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::{AbstractTransport, supports_with_options};
use symfony_notifier::{Error, Result};

use crate::JoliNotifOptions;
use crate::jolinotif::{Notification, NotifierInterface};

const HOST: &str = "localhost";

/// `final class JoliNotifTransport extends AbstractTransport`.
pub struct JoliNotifTransport {
    base: AbstractTransport,
    joli_notifier: Arc<dyn NotifierInterface>,
}

impl std::fmt::Debug for JoliNotifTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JoliNotifTransport").finish_non_exhaustive()
    }
}

impl JoliNotifTransport {
    /// `JoliNotifTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\JoliNotif\\JoliNotifTransport";

    /// `new JoliNotifTransport($joliNotifier, $dispatcher)`.
    #[must_use]
    pub fn new(
        joli_notifier: Arc<dyn NotifierInterface>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        Self {
            base: AbstractTransport::new(dispatcher),
            joli_notifier,
        }
    }

    fn dsn_string(&self) -> String {
        format!("jolinotif://{}", self.base.endpoint(HOST))
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<DesktopMessage, JoliNotifOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(desktop) = message.downcast_ref::<DesktopMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                DesktopMessage::CLASS,
                message.class(),
            ));
        };

        let given = message.options();
        let options = match &given {
            Some(options) => Some(
                (&**options as &dyn Any)
                    .downcast_ref::<JoliNotifOptions>()
                    .ok_or_else(|| {
                        Error::unsupported_options(
                            Self::CLASS,
                            JoliNotifOptions::CLASS,
                            &options.class(),
                        )
                    })?,
            ),
            None => None,
        };

        let sent = self
            .joli_notifier
            .send(&joli_notification(desktop, options))
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        if !sent {
            return Err(Error::runtime(format!(
                "An error occurred while sending a notification via the \"{}\" transport.",
                Self::CLASS
            )));
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }
}

/// `buildJoliNotificationObject($message, $options)`.
fn joli_notification(message: &DesktopMessage, options: Option<&JoliNotifOptions>) -> Notification {
    let mut notification = Notification::new()
        .set_title(&message.subject())
        .set_body(&message.get_content());
    let Some(options) = options else {
        return notification;
    };
    if let Some(icon) = options
        .get_icon_path()
        .filter(|path| !path.is_empty() && *path != "0")
    {
        notification = notification.set_icon(icon);
    }
    for (key, value) in options.get_extra_options() {
        notification =
            notification.add_option(&String::from_utf8_lossy(&key.bytes()), value.clone());
    }
    notification
}

symfony_notifier::abstract_transport!(JoliNotifTransport);
