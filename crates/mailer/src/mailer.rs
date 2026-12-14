//! Port of Symfony\Component\Mailer\Mailer.php and MailerInterface.php.
//!
//! With a message bus (feature `messenger`) the mailer dispatches a
//! `SendEmailMessage`; without one it sends through its transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Mailer.php MailerInterface.php

#[cfg(feature = "messenger")]
use std::sync::Arc;

#[cfg(feature = "messenger")]
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
#[cfg(feature = "messenger")]
use symfony_messenger::MessageBusInterface;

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

/// `final class Mailer implements MailerInterface`.
#[derive(Clone)]
pub struct Mailer {
    transport: SharedTransport,
    #[cfg(feature = "messenger")]
    bus: Option<Arc<dyn MessageBusInterface>>,
    #[cfg(feature = "messenger")]
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

impl Mailer {
    /// `new Mailer($transport)`.
    pub fn new(transport: SharedTransport) -> Self {
        Self {
            transport,
            #[cfg(feature = "messenger")]
            bus: None,
            #[cfg(feature = "messenger")]
            dispatcher: None,
        }
    }

    /// `new Mailer($transport, $bus, $dispatcher)`.
    #[cfg(feature = "messenger")]
    pub fn with_bus(
        transport: SharedTransport,
        bus: Option<Arc<dyn MessageBusInterface>>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        Self {
            transport,
            bus,
            dispatcher,
        }
    }

    /// The transport.
    pub fn transport(&self) -> &SharedTransport {
        &self.transport
    }

    /// `send()` through the bus: a `MessageEvent` (queued) on a copy of
    /// the message first, so listeners can add stamps or reject it.
    #[cfg(feature = "messenger")]
    fn send_to_bus(
        &self,
        bus: &Arc<dyn MessageBusInterface>,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<()> {
        use symfony_messenger::exception::{
            HandlerFailedException, WrappedExceptions as _, downcast,
        };

        use crate::envelope::Envelope;
        use crate::event::MessageEvent;
        use crate::exception::Error;
        use crate::messenger::{MailerThrowable, SendEmailMessage};

        let mut stamps = Vec::new();
        if let Some(dispatcher) = &self.dispatcher {
            // the listeners act on a copy: the original message is the one
            // dispatched, and the listeners run again when the transport
            // sends it
            let cloned_message = message.clone_message();
            let cloned_envelope = match envelope {
                Some(envelope) => envelope.clone_envelope(),
                None => EnvelopeRef::new(Envelope::create(&cloned_message)?),
            };
            let mut event = MessageEvent::new(
                cloned_message,
                cloned_envelope,
                self.transport.to_string(),
                true,
            );
            dispatcher
                .dispatch(&mut event, None)
                .map_err(Error::from_throwable)?;
            stamps = event.get_stamps()?.to_vec();
            if event.is_rejected() {
                return Ok(());
            }
        }

        let send = SendEmailMessage::new(message.clone(), envelope.cloned());
        match bus.dispatch(Arc::new(send), stamps) {
            Ok(_) => Ok(()),
            Err(error) => {
                if let Some(failed) = downcast::<HandlerFailedException>(&error) {
                    for (_, nested) in failed.exceptions() {
                        if nested.is_a(crate::exception::TRANSPORT_EXCEPTION_INTERFACE) {
                            return Err(MailerThrowable::error_of(nested));
                        }
                    }
                }
                Err(MailerThrowable::error_of(&error))
            }
        }
    }
}

impl std::fmt::Debug for Mailer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mailer")
            .field("transport", &self.transport.to_string())
            .finish_non_exhaustive()
    }
}

impl MailerInterface for Mailer {
    fn send(&self, message: &SharedMessage, envelope: Option<&EnvelopeRef>) -> Result<()> {
        #[cfg(feature = "messenger")]
        if let Some(bus) = &self.bus {
            return self.send_to_bus(bus, message, envelope);
        }
        self.transport.send(message, envelope)?;
        Ok(())
    }
}
