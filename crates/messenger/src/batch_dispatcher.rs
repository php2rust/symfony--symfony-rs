//! Port of Symfony\Component\Messenger\BatchDispatcher.php: dispatches
//! messages on a bus and sends them to their transports in batches.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger BatchDispatcher.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;

use crate::exception::Result;
use crate::stamp::Stamp;
use crate::transport::batch_collector::BatchCollector;
use crate::{Envelope, MessageBusInterface};

/// `BatchDispatcher` (final): each message goes through the middleware of
/// the bus on its own, but sending it is deferred until all the messages
/// went through. Messages are grouped by sender, and each message keeps the
/// order of its senders.
#[derive(Clone)]
pub struct BatchDispatcher {
    bus: Arc<dyn MessageBusInterface>,
}

impl fmt::Debug for BatchDispatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BatchDispatcher").finish_non_exhaustive()
    }
}

/// Closes the collector also when the callback panics, as PHP's
/// `finally` does.
struct Close<'a>(&'a BatchCollector);

impl Drop for Close<'_> {
    fn drop(&mut self) {
        self.0.close();
    }
}

impl BatchDispatcher {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\BatchDispatcher";

    /// `new BatchDispatcher($bus)`.
    pub fn new(bus: Arc<dyn MessageBusInterface>) -> Self {
        Self { bus }
    }

    /// `dispatch($messages, $stamps)`: messages, or messages in envelopes,
    /// each with the same added stamps. Gives the envelopes in the order of
    /// the messages.
    ///
    /// # Errors
    ///
    /// The exception of a message that fails to go through the bus (none of
    /// the messages is sent then); a `BatchSendFailedException` when some
    /// messages could not be sent.
    #[track_caller]
    pub fn dispatch(
        &self,
        messages: impl IntoIterator<Item = Object>,
        stamps: &[Stamp],
    ) -> Result<Vec<Envelope>> {
        // Not a callback of `run()`: a closure would hide the caller from
        // `TraceableMessageBus`.
        let collector = BatchCollector::new(Arc::clone(&self.bus));
        {
            let _close = Close(&collector);
            for message in messages {
                collector
                    .dispatch(message, stamps.to_vec())
                    .inspect_err(|_| collector.abort())?;
            }
        }

        collector.flush()
    }

    /// `run($callback)`: calls the callback with a bus whose messages are
    /// sent in a batch once the callback returns. The envelopes that the
    /// bus returns carry no `TransportMessageIdStamp` yet.
    ///
    /// # Errors
    ///
    /// The error of the callback (none of the messages is sent then); a
    /// `BatchSendFailedException` when some messages could not be sent.
    pub fn run(
        &self,
        callback: impl FnOnce(&Arc<dyn MessageBusInterface>) -> Result<()>,
    ) -> Result<Vec<Envelope>> {
        let collector = BatchCollector::new(Arc::clone(&self.bus));
        {
            // a message that reaches its senders later, like one queued by DispatchAfterCurrentBusMiddleware, is sent on its own
            let _close = Close(&collector);
            let bus: Arc<dyn MessageBusInterface> = Arc::clone(&collector) as _;
            callback(&bus).inspect_err(|_| collector.abort())?;
        }

        collector.flush()
    }
}
