//! PHP object handles for the messages and envelopes the mailer passes
//! around: a listener that changes the message of a `MessageEvent`, or
//! the headers of the message a caller still holds, changes the one
//! object everyone sees, as in PHP. `clone` (a new object) is
//! [`SharedMessage::clone_message`] and [`EnvelopeRef::clone_envelope`];
//! Rust's `clone()` gives the same handle, and `===` is `same()`.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use symfony_mime::header::Headers;
use symfony_mime::raw_message::RawMessage;
use symfony_mime::{AnyMessage, Email, Message};

use crate::envelope::Envelope;

/// A `RawMessage` object (a `Message`, an `Email`, ...).
#[derive(Debug, Clone)]
pub struct SharedMessage(Arc<Mutex<AnyMessage>>);

impl SharedMessage {
    /// The object of `message`.
    pub fn new(message: impl Into<AnyMessage>) -> Self {
        Self(Arc::new(Mutex::new(message.into())))
    }

    /// The message, locked.
    pub fn lock(&self) -> MutexGuard<'_, AnyMessage> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$a === $b`.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// `clone $message`.
    #[must_use]
    pub fn clone_message(&self) -> Self {
        Self::new(self.lock().clone())
    }

    /// `RawMessage::class === $message::class`.
    pub fn is_raw(&self) -> bool {
        matches!(*self.lock(), AnyMessage::Raw(_))
    }

    /// `$message instanceof Message`.
    pub fn is_message(&self) -> bool {
        !self.is_raw()
    }

    /// `$message instanceof Email`.
    pub fn is_email(&self) -> bool {
        matches!(*self.lock(), AnyMessage::Email(_))
    }

    /// `get_debug_type($message)`.
    pub fn class(&self) -> &'static str {
        match &*self.lock() {
            AnyMessage::Raw(_) => "Symfony\\Component\\Mime\\RawMessage",
            AnyMessage::Message(_) => "Symfony\\Component\\Mime\\Message",
            AnyMessage::Email(email) => email.class(),
        }
    }

    /// `$message->getHeaders()` of a `Message`, read by `f`; `None` for a
    /// `RawMessage`.
    pub fn with_headers<R>(&self, f: impl FnOnce(&Headers) -> R) -> Option<R> {
        let message = self.lock();
        headers(&message).map(f)
    }

    /// `$message->getHeaders()` of a `Message`, changed by `f`; `None` for
    /// a `RawMessage`.
    pub fn with_headers_mut<R>(&self, f: impl FnOnce(&mut Headers) -> R) -> Option<R> {
        let mut message = self.lock();
        headers_mut(&mut message).map(f)
    }

    /// The `Email`, changed by `f`; `None` for another class.
    pub fn with_email_mut<R>(&self, f: impl FnOnce(&mut Email) -> R) -> Option<R> {
        match &mut *self.lock() {
            AnyMessage::Email(email) => Some(f(email)),
            _ => None,
        }
    }
}

impl From<Arc<Mutex<AnyMessage>>> for SharedMessage {
    /// The same object as `message`.
    fn from(message: Arc<Mutex<AnyMessage>>) -> Self {
        Self(message)
    }
}

impl From<RawMessage> for SharedMessage {
    fn from(message: RawMessage) -> Self {
        Self::new(message)
    }
}

impl From<Message> for SharedMessage {
    fn from(message: Message) -> Self {
        Self::new(message)
    }
}

impl From<Email> for SharedMessage {
    fn from(message: Email) -> Self {
        Self::new(message)
    }
}

/// The headers of a `Message`.
pub fn headers(message: &AnyMessage) -> Option<&Headers> {
    match message {
        AnyMessage::Raw(_) => None,
        AnyMessage::Message(m) => Some(m.get_headers()),
        AnyMessage::Email(e) => Some(e.get_headers()),
    }
}

/// The headers of a `Message`, to change.
pub fn headers_mut(message: &mut AnyMessage) -> Option<&mut Headers> {
    match message {
        AnyMessage::Raw(_) => None,
        AnyMessage::Message(m) => Some(m.get_headers_mut()),
        AnyMessage::Email(e) => Some(e.get_headers_mut()),
    }
}

/// An `Envelope` object (or a `DelayedEnvelope`).
#[derive(Debug, Clone)]
pub struct EnvelopeRef(Arc<Mutex<Envelope>>);

impl EnvelopeRef {
    /// The object of `envelope`.
    pub fn new(envelope: Envelope) -> Self {
        Self(Arc::new(Mutex::new(envelope)))
    }

    /// The envelope, locked.
    pub fn lock(&self) -> MutexGuard<'_, Envelope> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$a === $b`.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// `clone $envelope`.
    #[must_use]
    pub fn clone_envelope(&self) -> Self {
        Self::new(self.lock().clone())
    }
}

impl From<Envelope> for EnvelopeRef {
    fn from(envelope: Envelope) -> Self {
        Self::new(envelope)
    }
}
