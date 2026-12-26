//! Port of Messenger/SchedulerTransport.php: a messenger transport that
//! receives the due messages of a schedule.
//!
//! `get()` gives the messages of one run of the generator as a list,
//! where PHP yields them one by one.
//!
//! Upstream: symfony/scheduler Messenger/SchedulerTransport.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use symfony_deprecation_contracts::trigger_deprecation;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::redispatch_message::RedispatchMessage;
use symfony_messenger::stamp::{RedispatchStamp, Stamp, TransportNamesStamp, TrustStamp};
use symfony_messenger::transport::TransportInterface;
use symfony_messenger::transport::receiver::ReceiverInterface;
use symfony_messenger::transport::sender::SenderInterface;

use super::scheduled_stamp::ScheduledStamp;
use super::throwable::SchedulerThrowable;
use crate::exception::Error;
use crate::generator::MessageGeneratorInterface;

/// A message generator the transport can share between threads.
pub type SharedGenerator = Box<dyn MessageGeneratorInterface + Send>;

/// `SchedulerTransport`.
pub struct SchedulerTransport {
    message_generator: Mutex<SharedGenerator>,
    use_messenger_routing: Option<bool>,
}

impl fmt::Debug for SchedulerTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SchedulerTransport").finish_non_exhaustive()
    }
}

impl SchedulerTransport {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Messenger\\SchedulerTransport";

    /// `new SchedulerTransport($messageGenerator, $useMessengerRouting)`:
    /// whether a message goes to the transports that Messenger's routing
    /// configures for it, rather than to its handler. `None` means that
    /// the application did not choose, which is deprecated since Symfony
    /// 8.2; PHP's default is `false`.
    pub fn new(message_generator: SharedGenerator, use_messenger_routing: Option<bool>) -> Self {
        super::scheduled_stamp::register_classes();
        Self {
            message_generator: Mutex::new(message_generator),
            use_messenger_routing,
        }
    }

    /// `getMessageGenerator()`, given to `f`.
    pub fn with_message_generator<R>(
        &self,
        f: impl FnOnce(&mut dyn MessageGeneratorInterface) -> R,
    ) -> R {
        let mut generator = self
            .message_generator
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        f(&mut **generator)
    }
}

impl ReceiverInterface for SchedulerTransport {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.with_message_generator(|generator| {
            let mut envelopes = Vec::new();
            for item in generator.messages() {
                let (context, mut message) = item.map_err(SchedulerThrowable::throwable)?;
                let mut stamps: Vec<Stamp> = vec![
                    Arc::new(ScheduledStamp::new(context)),
                    Arc::new(TrustStamp::trusted()),
                ];
                if let Some(redispatch) = RedispatchMessage::of(&message) {
                    stamps.push(Arc::new(RedispatchStamp::new()));

                    // unlike the RedispatchStamp, this stamp is kept by the
                    // failure transport, for messenger:failed:retry --redispatch
                    let transport_names = redispatch.transport_names.not_empty();
                    if !transport_names.is_empty() {
                        stamps.push(Arc::new(TransportNamesStamp::new(transport_names)));
                    }

                    message = Arc::clone(&redispatch.envelope);
                } else {
                    match self.use_messenger_routing {
                        None => trigger_deprecation(
                            b"symfony/scheduler",
                            b"8.2",
                            b"Not setting the \"scheduler.use_messenger_routing\" configuration option is deprecated, it will default to \"true\" in version 9.0.",
                        ),
                        Some(true) => stamps.push(Arc::new(RedispatchStamp::new())),
                        Some(false) => {}
                    }
                }
                envelopes.push(Envelope::wrap(message, stamps));
            }
            Ok(envelopes)
        })
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        // ignore
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        // ignore
        Ok(())
    }
}

impl SenderInterface for SchedulerTransport {
    fn send(&self, _envelope: Envelope) -> Result<Envelope> {
        Err(SchedulerThrowable::throwable(Error::logic(format!(
            "\"{}\" cannot send messages.",
            Self::CLASS
        ))))
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl TransportInterface for SchedulerTransport {}
