//! Port of Symfony\Component\Mailer\Transport\NullTransport.php: a
//! transport that sends nothing.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/NullTransport.php

use std::fmt;
use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::exception::Result;
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::abstract_transport::AbstractTransport;
use crate::transport::transport_interface::TransportInterface;

/// `final class NullTransport extends AbstractTransport implements
/// RemoteTemplateTransportInterface`.
#[derive(Debug)]
pub struct NullTransport {
    base: AbstractTransport,
}

impl Default for NullTransport {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl NullTransport {
    /// `NullTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Transport\\NullTransport";

    /// `new NullTransport($dispatcher, $logger)`.
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            base: AbstractTransport::new(dispatcher, logger)
                .with_class(Self::CLASS)
                .with_remote_templates(),
        }
    }

    /// The `AbstractTransport` part (`setMaxPerSecond()`).
    pub fn base(&self) -> &AbstractTransport {
        &self.base
    }
}

impl TransportInterface for NullTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.base
            .send(&self.to_string(), message, envelope, |_| Ok(()))
    }

    fn abstract_transport(&self) -> Option<&AbstractTransport> {
        Some(&self.base)
    }
}

impl fmt::Display for NullTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("null://")
    }
}
