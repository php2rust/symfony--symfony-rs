//! Port of Symfony\Component\Messenger\Middleware\DispatchOnFailureMiddleware.php:
//! dispatches the failure message of a message whose synchronous handling
//! throws, then throws the exception again.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/DispatchOnFailureMiddleware.php

use std::fmt;
use std::sync::Arc;

use psr_log::LoggerInterface;

use super::{MiddlewareInterface, StackInterface};
use crate::exception::Result;
use crate::failure::FailureMessageDispatcher;
use crate::stamp::{BatchStamp, ReceivedStamp};
use crate::{Envelope, MessageBusInterface};

/// `DispatchOnFailureMiddleware` (final). It must run before
/// `DispatchAfterCurrentBusMiddleware`, and should run before the
/// middleware that opens a transaction. A message received from a transport
/// is skipped: the worker decides when it fails for good.
pub struct DispatchOnFailureMiddleware {
    bus: Arc<dyn MessageBusInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl fmt::Debug for DispatchOnFailureMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DispatchOnFailureMiddleware")
            .finish_non_exhaustive()
    }
}

impl DispatchOnFailureMiddleware {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Middleware\\DispatchOnFailureMiddleware";

    /// `new DispatchOnFailureMiddleware($bus, $logger)`.
    pub fn new(
        bus: Arc<dyn MessageBusInterface>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self { bus, logger }
    }
}

impl MiddlewareInterface for DispatchOnFailureMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if envelope.last(ReceivedStamp::CLASS).is_some() {
            return stack.next().handle(envelope, stack);
        }

        let returned_envelope = stack
            .next()
            .handle(envelope.clone(), stack)
            .inspect_err(|e| {
                FailureMessageDispatcher::dispatch(
                    &*self.bus,
                    self.logger.as_deref(),
                    &envelope,
                    e,
                );
            })?;

        if let Some(batch_stamp) = returned_envelope.last_of::<BatchStamp>(BatchStamp::CLASS) {
            let bus = Arc::clone(&self.bus);
            let logger = self.logger.clone();
            batch_stamp.on_failure(move |e| {
                if let Some(e) = e {
                    FailureMessageDispatcher::dispatch(&*bus, logger.as_deref(), &envelope, e);
                }
                Ok(())
            });
        }

        Ok(returned_envelope)
    }
}
