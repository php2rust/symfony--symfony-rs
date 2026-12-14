//! Port of Messenger/SchedulerTransport.php: a messenger transport that
//! receives the due messages of a schedule.
//!
//! `get()` gives the messages of one run of the generator as a list,
//! where PHP yields them one by one.
//!
//! Upstream: symfony/scheduler Messenger/SchedulerTransport.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::redispatch_message::RedispatchMessage;
use symfony_messenger::stamp::Stamp;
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
}

impl fmt::Debug for SchedulerTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SchedulerTransport").finish_non_exhaustive()
    }
}

impl SchedulerTransport {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Messenger\\SchedulerTransport";

    /// `new SchedulerTransport($messageGenerator)`.
    pub fn new(message_generator: SharedGenerator) -> Self {
        Self {
            message_generator: Mutex::new(message_generator),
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
                let stamp: Stamp = Arc::new(ScheduledStamp::new(context));
                if let Some(redispatch) = RedispatchMessage::of(&message) {
                    message = RedispatchMessage::new(
                        Envelope::wrap(Arc::clone(&redispatch.envelope), vec![Arc::clone(&stamp)])
                            .into_object(),
                        redispatch.transport_names.clone(),
                    )
                    .into_object();
                }
                envelopes.push(Envelope::wrap(message, vec![stamp]));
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
