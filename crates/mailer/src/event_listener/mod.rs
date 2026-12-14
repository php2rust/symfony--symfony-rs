//! The `EventListener` namespace: the subscribers of the mailer events.
//!
//! Upstream: none

pub mod dkim_signed_message_listener;
pub mod envelope_listener;
pub mod message_listener;
pub mod message_logger_listener;
#[cfg(feature = "messenger")]
pub mod messenger_transport_listener;
mod signing;
pub mod smime_certificate_repository_interface;
pub mod smime_encrypted_message_listener;
pub mod smime_signed_message_listener;

pub use dkim_signed_message_listener::DkimSignedMessageListener;
pub use envelope_listener::EnvelopeListener;
pub use message_listener::MessageListener;
pub use message_logger_listener::MessageLoggerListener;
#[cfg(feature = "messenger")]
pub use messenger_transport_listener::MessengerTransportListener;
pub use smime_certificate_repository_interface::SmimeCertificateRepositoryInterface;
pub use smime_encrypted_message_listener::SmimeEncryptedMessageListener;
pub use smime_signed_message_listener::SmimeSignedMessageListener;
use symfony_event_dispatcher::Throwable;
use symfony_event_dispatcher_contracts::EventObject;

use crate::event::MessageEvent;
use crate::exception::{Class, Error};

/// The `MessageEvent` argument of a listener method, or the PHP
/// `TypeError` for another event.
pub(crate) fn message_event<'a>(
    class: &str,
    method: &str,
    event: &'a mut dyn EventObject,
) -> Result<&'a mut MessageEvent, Throwable> {
    event.downcast_mut::<MessageEvent>().ok_or_else(|| {
        Box::new(Error::new(
            Class::Other(vec![
                "TypeError".to_owned(),
                "Error".to_owned(),
                "Throwable".to_owned(),
            ]),
            format!(
                "{class}::{method}(): Argument #1 ($event) must be of type {}",
                MessageEvent::CLASS
            ),
        )) as Throwable
    })
}

/// A listener error, as the dispatcher passes it on.
pub(crate) fn throwable(error: Error) -> Throwable {
    Box::new(error)
}
