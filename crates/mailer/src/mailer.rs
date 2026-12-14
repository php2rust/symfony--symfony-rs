//! Port of Symfony\Component\Mailer\Mailer.php and MailerInterface.php.
//!
//! The message bus path (`SendEmailMessage` over symfony/messenger) is not
//! ported yet: a `Mailer` sends through its transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Mailer.php

use crate::exception::Result;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::SharedTransport;

/// `interface MailerInterface`.
pub trait MailerInterface: Send + Sync {
    /// `send($message, $envelope)`.
    ///
    /// # Errors
    ///
    /// The transport's exceptions.
    fn send(&self, message: &SharedMessage, envelope: Option<&EnvelopeRef>) -> Result<()>;
}

/// `final class Mailer implements MailerInterface`, without a bus.
#[derive(Clone)]
pub struct Mailer {
    transport: SharedTransport,
}

impl Mailer {
    /// `new Mailer($transport)`.
    pub fn new(transport: SharedTransport) -> Self {
        Self { transport }
    }

    /// The transport.
    pub fn transport(&self) -> &SharedTransport {
        &self.transport
    }
}

impl std::fmt::Debug for Mailer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mailer")
            .field("transport", &self.transport.to_string())
            .finish()
    }
}

impl MailerInterface for Mailer {
    fn send(&self, message: &SharedMessage, envelope: Option<&EnvelopeRef>) -> Result<()> {
        self.transport.send(message, envelope)?;
        Ok(())
    }
}
