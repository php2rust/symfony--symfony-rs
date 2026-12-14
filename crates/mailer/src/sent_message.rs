//! Port of Symfony\Component\Mailer\SentMessage.php: a message as a
//! transport sent it, with its envelope, its `Message-ID` and the
//! transport's debug log.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer SentMessage.php

use symfony_mime::AnyMessage;
use symfony_mime::raw_message::RawMessage;

use crate::exception::Result;
use crate::shared::{EnvelopeRef, SharedMessage, headers, headers_mut};

/// `class SentMessage`.
#[derive(Debug, Clone)]
pub struct SentMessage {
    original: SharedMessage,
    raw: SharedMessage,
    envelope: EnvelopeRef,
    message_id: Option<String>,
    debug: String,
}

impl SentMessage {
    /// `new SentMessage($message, $envelope)`: for a `Message`, a copy with
    /// a `Message-ID` (one is generated when it has none), as a
    /// `RawMessage`.
    ///
    /// # Errors
    ///
    /// What `ensureValidity()`, `generateMessageId()` and `toIterable()`
    /// throw.
    pub fn new(message: &SharedMessage, envelope: EnvelopeRef) -> Result<Self> {
        message.lock().ensure_validity()?;
        let mut message_id = None;
        let raw = if message.is_message() {
            let mut copy: AnyMessage = message.lock().clone();
            let has_id = headers(&copy).is_some_and(|h| h.has("Message-ID"));
            if !has_id {
                let id = match &copy {
                    AnyMessage::Message(m) => m.generate_message_id()?,
                    AnyMessage::Email(e) => e.as_message().generate_message_id()?,
                    AnyMessage::Raw(_) => String::new(),
                };
                if let Some(headers) = headers_mut(&mut copy) {
                    headers.add_id_header("Message-ID", [id])?;
                }
            }
            message_id = headers(&copy)
                .and_then(|h| h.get("Message-ID"))
                .and_then(|h| match h {
                    symfony_mime::header::Header::Identification(h) => h
                        .get_id()
                        .map(|id| String::from_utf8_lossy(id).into_owned()),
                    _ => None,
                });
            SharedMessage::new(RawMessage::from_chunks(copy.to_iterable()?))
        } else {
            message.clone()
        };
        Ok(Self {
            original: message.clone(),
            raw,
            envelope,
            message_id,
            debug: String::new(),
        })
    }

    /// `getMessage()`: the message as sent.
    pub fn get_message(&self) -> &SharedMessage {
        &self.raw
    }

    /// `getOriginalMessage()`.
    pub fn get_original_message(&self) -> &SharedMessage {
        &self.original
    }

    /// `getEnvelope()`.
    pub fn get_envelope(&self) -> &EnvelopeRef {
        &self.envelope
    }

    /// `setMessageId()`.
    pub fn set_message_id(&mut self, id: impl Into<String>) {
        self.message_id = Some(id.into());
    }

    /// `getMessageId()`; `None` where PHP reads the uninitialized property
    /// (a `RawMessage` without a set id).
    pub fn get_message_id(&self) -> Option<&str> {
        self.message_id.as_deref()
    }

    /// `getDebug()`.
    pub fn get_debug(&self) -> &str {
        &self.debug
    }

    /// `appendDebug()`.
    pub fn append_debug(&mut self, debug: &str) {
        self.debug.push_str(debug);
    }

    /// `toString()`.
    ///
    /// # Errors
    ///
    /// What the message's `toString()` throws.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        Ok(self.raw.lock().to_string()?)
    }

    /// `toIterable()`.
    ///
    /// # Errors
    ///
    /// What the message's `toIterable()` throws.
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        Ok(self.raw.lock().to_iterable()?)
    }
}
