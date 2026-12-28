//! Port of Symfony\Component\Messenger\Execution\ParallelExecutionFailureSanitizer.php:
//! prepares a failure that a parallel worker sends to its parent.
//!
//! The workers are threads, so an error reaches the parent as it is: what
//! upstream does to errors that PHP cannot serialize is not needed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Execution/ParallelExecutionFailureSanitizer.php

use std::sync::Arc;

use crate::Envelope;
#[cfg(feature = "validator")]
use crate::exception::ValidationFailedException;
use crate::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Throwable, WrappedExceptions,
    WrappedList, downcast,
};
use crate::stamp::{AckStamp, NoAutoAckStamp};

/// `ParallelExecutionFailureSanitizer::decorateFailedEnvelope($envelope)`:
/// without the stamps that only the worker can use.
pub fn decorate_failed_envelope(envelope: &Envelope) -> Envelope {
    envelope
        .without_stamps_of_type(AckStamp::CLASS)
        .without_stamps_of_type(NoAutoAckStamp::CLASS)
}

/// `ParallelExecutionFailureSanitizer::sanitizeError($error, $envelope)`:
/// the error around `envelope`.
pub fn sanitize_error(error: &Throwable, envelope: &Envelope) -> Throwable {
    if let Some(failed) = downcast::<HandlerFailedException>(error) {
        return HandlerFailedException::new(
            envelope.clone(),
            sanitize_wrapped_exceptions(failed.exceptions(), envelope),
        )
        .into_throwable();
    }

    if let Some(delayed) = downcast::<DelayedMessageHandlingException>(error) {
        return DelayedMessageHandlingException::new(
            sanitize_wrapped_exceptions(delayed.exceptions(), envelope),
            Some(envelope.clone()),
        )
        .into_throwable();
    }

    #[cfg(feature = "validator")]
    if let Some(failed) = downcast::<ValidationFailedException>(error) {
        return ValidationFailedException::new(
            Arc::clone(failed.get_violating_message()),
            failed.get_violations().clone(),
            Some(envelope.clone()),
        )
        .into_throwable();
    }

    Arc::clone(error)
}

/// `sanitizeWrappedExceptions($exceptions, $envelope)`.
fn sanitize_wrapped_exceptions(
    exceptions: &[(php2rs_compatibility_tools::value::Key, Throwable)],
    envelope: &Envelope,
) -> WrappedList {
    exceptions
        .iter()
        .map(|(key, exception)| (key.clone(), sanitize_error(exception, envelope)))
        .collect()
}
