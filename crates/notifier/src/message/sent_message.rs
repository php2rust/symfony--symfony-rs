//! Port of symfony/notifier Message/SentMessage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Message/SentMessage.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::SharedMessage;

/// `class SentMessage`: shared, as PHP's object is (events and callers
/// hold the same one).
#[derive(Clone)]
pub struct SentMessage(Arc<Inner>);

struct Inner {
    original: SharedMessage,
    transport: String,
    info: PhpArray,
    message_id: Mutex<Option<String>>,
    /// A subclass's own state (`SlackSentMessage`'s channel id, ...).
    subclass: Option<Box<dyn Any + Send + Sync>>,
}

impl fmt::Debug for SentMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SentMessage")
            .field("original", &self.0.original)
            .field("transport", &self.0.transport)
            .field("info", &self.0.info)
            .field("message_id", &self.get_message_id())
            .finish()
    }
}

impl SentMessage {
    /// `new SentMessage($original, $transport, $info)`.
    pub fn new(original: SharedMessage, transport: impl Into<String>, info: PhpArray) -> Self {
        Self(Arc::new(Inner {
            original,
            transport: transport.into(),
            info,
            message_id: Mutex::new(None),
            subclass: None,
        }))
    }

    /// `new <Subclass>($original, $transport, ...)`: a sent message of a
    /// subclass, which holds the subclass's own state; read it back with
    /// [`Self::subclass`] (`$sentMessage instanceof <Subclass>`).
    pub fn with_subclass(
        original: SharedMessage,
        transport: impl Into<String>,
        info: PhpArray,
        subclass: Box<dyn Any + Send + Sync>,
    ) -> Self {
        Self(Arc::new(Inner {
            original,
            transport: transport.into(),
            info,
            message_id: Mutex::new(None),
            subclass: Some(subclass),
        }))
    }

    /// The subclass state that [`Self::with_subclass`] stored, when it is
    /// a `T`.
    pub fn subclass<T: Any>(&self) -> Option<&T> {
        self.0.subclass.as_deref()?.downcast_ref()
    }

    /// `getOriginalMessage()`.
    pub fn get_original_message(&self) -> &SharedMessage {
        &self.0.original
    }

    /// `getTransport()`.
    pub fn get_transport(&self) -> &str {
        &self.0.transport
    }

    /// `setMessageId($id)`.
    pub fn set_message_id(&self, id: &str) {
        *self
            .0
            .message_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(id.to_owned());
    }

    /// `getMessageId()`.
    pub fn get_message_id(&self) -> Option<String> {
        self.0
            .message_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `getInfo()`.
    pub fn get_info(&self) -> &PhpArray {
        &self.0.info
    }

    /// `getInfo($key)`.
    pub fn get_info_key(&self, key: &str) -> Value {
        self.0
            .info
            .get(&Key::from(key))
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `$a === $b`.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
