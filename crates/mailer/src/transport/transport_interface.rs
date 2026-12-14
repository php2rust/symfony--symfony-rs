//! Port of Symfony\Component\Mailer\Transport\TransportInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/TransportInterface.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::exception::Result;
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};

/// `interface TransportInterface extends \Stringable`: `Display` is
/// `__toString()`; `Any` lets a caller reach the class (`instanceof`).
pub trait TransportInterface: Any + fmt::Display + Send + Sync {
    /// `send($message, $envelope)`: the sent message, or `None` when a
    /// listener rejected it.
    ///
    /// # Errors
    ///
    /// The transport's exceptions, and what a listener throws.
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>>;
}

/// A transport, shared as PHP shares objects.
pub type SharedTransport = Arc<dyn TransportInterface>;
