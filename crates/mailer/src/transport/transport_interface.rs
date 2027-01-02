//! Port of Symfony\Component\Mailer\Transport\TransportInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/TransportInterface.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

#[cfg(feature = "rate-limiter")]
use symfony_rate_limiter::RateLimiterFactoryInterface;

use crate::exception::Result;
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::abstract_transport::AbstractTransport;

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

    /// The `AbstractTransport` part of a transport that extends it
    /// (`$transport instanceof AbstractTransport`).
    fn abstract_transport(&self) -> Option<&AbstractTransport> {
        None
    }

    /// `setRateLimiterFactory($rateLimiterFactory)` of a transport that
    /// extends `AbstractTransport`; another one ignores it.
    #[cfg(feature = "rate-limiter")]
    fn set_rate_limiter_factory(&self, rate_limiter_factory: Arc<dyn RateLimiterFactoryInterface>) {
        if let Some(transport) = self.abstract_transport() {
            transport.set_rate_limiter_factory(rate_limiter_factory);
        }
    }

    /// `stop()` of an `SmtpTransport`, a `SendmailTransport` or a
    /// `RoundRobinTransport`: closes the connection, which the next message
    /// opens again. Another transport has no connection to close.
    ///
    /// # Errors
    ///
    /// What the stream's `terminate()` throws.
    fn stop_connection(&self) -> Result<()> {
        Ok(())
    }
}

/// A transport, shared as PHP shares objects.
pub type SharedTransport = Arc<dyn TransportInterface>;
