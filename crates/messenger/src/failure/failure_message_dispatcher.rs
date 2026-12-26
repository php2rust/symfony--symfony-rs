//! Port of Symfony\Component\Messenger\Failure\FailureMessageDispatcher.php:
//! dispatches the messages named by the `DispatchOnFailureStamp`s of
//! failed envelopes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Failure/FailureMessageDispatcher.php

use std::sync::Arc;

use psr_log::{Context, ContextValue, LoggerInterface};

use crate::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Throwable, ThrowableError,
    WrappedExceptions as _, downcast,
};
use crate::middleware::FlowContextMiddleware;
use crate::stamp::{
    BusNameStamp, CausationStamp, DispatchOnFailureStamp, ErrorDetailsStamp, FailedMessageStamp,
    MessageIdStamp, NON_SENDABLE_STAMP_INTERFACE, Stamp, TrustStamp, stamp, stamp_as,
};
use crate::{Envelope, MessageBusInterface};

/// `FailureMessageDispatcher` (final, internal).
#[derive(Debug, Clone, Copy)]
pub struct FailureMessageDispatcher;

impl FailureMessageDispatcher {
    /// `FailureMessageDispatcher::dispatch($bus, $logger, $failedEnvelope,
    /// $throwable)`: whether the failure message of the failed envelope was
    /// dispatched, possibly for a delayed message that shares its stamp. A
    /// failure to dispatch a failure message is logged and swallowed.
    pub fn dispatch(
        bus: &dyn MessageBusInterface,
        logger: Option<&dyn LoggerInterface>,
        failed_envelope: &Envelope,
        throwable: &Throwable,
    ) -> bool {
        let mut dispatched: Vec<(Stamp, bool)> = Vec::new();
        let find = |dispatched: &[(Stamp, bool)], stamp: &Stamp| {
            dispatched
                .iter()
                .find(|(other, _)| Arc::ptr_eq(other, stamp))
                .map(|(_, result)| *result)
        };

        if let Some(delayed) = downcast::<DelayedMessageHandlingException>(throwable) {
            for (_, exception) in
                delayed.get_wrapped_exceptions(Some(HandlerFailedException::CLASS), false)
            {
                let Some(envelope) = downcast::<HandlerFailedException>(&exception)
                    .map(HandlerFailedException::get_envelope)
                else {
                    continue;
                };
                if let Some(stamp) = envelope.last(DispatchOnFailureStamp::CLASS)
                    && find(&dispatched, &stamp).is_none()
                {
                    let result =
                        dispatch_failure_message(bus, logger, envelope, &stamp, &exception);
                    dispatched.push((stamp, result));
                }
            }
        }

        let Some(stamp) = failed_envelope.last(DispatchOnFailureStamp::CLASS) else {
            return false;
        };

        find(&dispatched, &stamp).unwrap_or_else(|| {
            dispatch_failure_message(bus, logger, failed_envelope, &stamp, throwable)
        })
    }
}

fn dispatch_failure_message(
    bus: &dyn MessageBusInterface,
    logger: Option<&dyn LoggerInterface>,
    failed_envelope: &Envelope,
    failure_stamp: &Stamp,
    throwable: &Throwable,
) -> bool {
    let Some(failure_stamp) = stamp_as::<DispatchOnFailureStamp>(failure_stamp) else {
        return false;
    };
    let envelope = Envelope::wrap(Arc::clone(failure_stamp.get_message()), Vec::new())
        .without_stamps_of_type(NON_SENDABLE_STAMP_INTERFACE)
        .with([
            stamp(FailedMessageStamp::new(Arc::clone(
                failed_envelope.get_message(),
            ))),
            stamp(ErrorDetailsStamp::create(throwable)),
        ]);

    let mut envelope = FlowContextMiddleware::propagate(envelope, failed_envelope);

    if envelope.last(CausationStamp::CLASS).is_none()
        && let Some(message_id) = failed_envelope.last_of::<MessageIdStamp>(MessageIdStamp::CLASS)
    {
        envelope = envelope.with_stamp(CausationStamp::new(message_id.get_id().clone()));
    }

    if envelope.last(BusNameStamp::CLASS).is_none()
        && let Some(bus_name_stamp) = failed_envelope.last(BusNameStamp::CLASS)
    {
        envelope = envelope.with([bus_name_stamp]);
    }

    if !TrustStamp::is_envelope_trusted(failed_envelope) {
        envelope = envelope.with_stamp(TrustStamp::untrusted());
    }

    let context = || -> Context {
        vec![
            (
                "class".to_owned(),
                ContextValue::from(failed_envelope.message_class()),
            ),
            (
                "failure_class".to_owned(),
                ContextValue::from(envelope.message_class()),
            ),
        ]
    };
    if let Some(logger) = logger {
        logger.info(
            "Dispatching {failure_class} because message {class} failed.",
            context(),
        );
    }

    if let Err(e) = bus.dispatch(envelope.clone().into_object(), Vec::new()) {
        if let Some(logger) = logger {
            let mut context = context();
            context.push((
                "exception".to_owned(),
                ContextValue::Exception(Arc::new(ThrowableError(e))),
            ));
            logger.error(
                "Failed dispatching {failure_class} after message {class} failed.",
                context,
            );
        }

        return false;
    }

    true
}
