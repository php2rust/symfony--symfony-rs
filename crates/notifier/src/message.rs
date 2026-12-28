//! Port of symfony/notifier Message: `MessageInterface`,
//! `MessageOptionsInterface`, `FromNotificationInterface` and the
//! messages.
//!
//! A message is a shared PHP object ([`SharedMessage`]): channels set its
//! transport, transports wrap it, the message bus dispatches it (it is a
//! `PhpObject`). Its setters take `&self`, as PHP's objects are shared.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Message/MessageInterface.php Message/MessageOptionsInterface.php Message/FromNotificationInterface.php

pub mod array_options;
pub mod chat_message;
pub mod desktop_message;
#[cfg(feature = "mailer")]
pub mod email_message;
pub mod null_message;
pub mod push_message;
pub mod sent_message;
pub mod sms_message;

use std::any::Any;
use std::fmt;
use std::sync::Arc;

pub use chat_message::ChatMessage;
pub use desktop_message::DesktopMessage;
#[cfg(feature = "mailer")]
pub use email_message::EmailMessage;
pub use null_message::NullMessage;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject};
pub use push_message::PushMessage;
pub use sent_message::SentMessage;
pub use sms_message::SmsMessage;

use crate::notification::SharedNotification;

/// `MessageOptionsInterface`.
pub trait MessageOptionsInterface: Any + Send + Sync + fmt::Debug {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;

    /// `getRecipientId()`.
    fn recipient_id(&self) -> Option<String>;

    /// `get_debug_type($options)`: the PHP class name (the Rust type name
    /// unless the type says otherwise).
    fn class(&self) -> String {
        std::any::type_name::<Self>()
            .rsplit("::")
            .next()
            .unwrap_or_default()
            .to_owned()
    }
}

/// Shared message options.
pub type SharedOptions = Arc<dyn MessageOptionsInterface>;

/// `MessageInterface`, and `FromNotificationInterface` for the messages
/// that implement it.
pub trait MessageInterface: PhpObject {
    /// `getRecipientId()`.
    fn recipient_id(&self) -> Option<String>;

    /// `getSubject()`.
    fn subject(&self) -> String;

    /// `getOptions()`.
    fn options(&self) -> Option<SharedOptions>;

    /// `getTransport()`.
    fn transport(&self) -> Option<String>;

    /// `getNotification()` of a `FromNotificationInterface`; `None` for
    /// the other messages.
    #[expect(
        clippy::option_option,
        reason = "not a FromNotificationInterface, or one without a notification"
    )]
    fn notification(&self) -> Option<Option<SharedNotification>> {
        None
    }
}

/// A shared message.
pub type SharedMessage = Arc<dyn MessageInterface>;

impl dyn MessageInterface {
    /// `$message instanceof $class` for a Rust message type.
    pub fn downcast_ref<T: MessageInterface>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref()
    }
}

/// `$a === $b` of two messages.
pub fn same(a: &SharedMessage, b: &SharedMessage) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// `$message` as a PHP object (for the message bus).
pub fn to_object(message: &SharedMessage) -> php2rs_compatibility_tools::value::Object {
    message.clone()
}

/// A field of a message, behind a lock.
pub(crate) struct Field<T>(std::sync::Mutex<T>);

impl<T: Clone> Field<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(value))
    }

    pub(crate) fn get(&self) -> T {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn set(&self, value: T) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = value;
    }
}

impl<T: Clone + fmt::Debug> fmt::Debug for Field<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.get().fmt(f)
    }
}

/// `get_object_vars()` entries of a string or null.
pub(crate) fn text(value: Option<String>) -> php2rs_compatibility_tools::value::Value {
    value.map_or(
        php2rs_compatibility_tools::value::Value::Null,
        php2rs_compatibility_tools::value::Value::from,
    )
}
