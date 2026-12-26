//! Port of Symfony\Component\Messenger\Retry\RetryDecider.php: what a
//! failure says about its retry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Retry/RetryDecider.php

use super::RetryStrategyInterface;
use crate::Envelope;
use crate::exception::{
    HandlerFailedException, MessengerException, Throwable, WrappedExceptions as _, downcast,
};

const RECOVERABLE_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Exception\\RecoverableExceptionInterface";
const UNRECOVERABLE_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Exception\\UnrecoverableExceptionInterface";

/// `$e instanceof RecoverableExceptionInterface && (!method_exists($e,
/// 'forceRetry') || $e->forceRetry())`.
fn forces_retry(e: &Throwable) -> bool {
    e.is_a(RECOVERABLE_EXCEPTION_INTERFACE)
        && downcast::<MessengerException>(e)
            .and_then(MessengerException::force_retry)
            .unwrap_or(true)
}

/// `$e->getRetryDelay()` of a `RecoverableExceptionInterface`.
fn retry_delay(e: &Throwable) -> Option<i64> {
    if !e.is_a(RECOVERABLE_EXCEPTION_INTERFACE) {
        return None;
    }
    downcast::<MessengerException>(e).and_then(MessengerException::retry_delay)
}

/// `RetryDecider` (final).
#[derive(Debug, Clone, Copy)]
pub struct RetryDecider;

impl RetryDecider {
    /// `RetryDecider::shouldRetry($e, $envelope, $retryStrategy)`.
    pub fn should_retry(
        e: &Throwable,
        envelope: &Envelope,
        retry_strategy: &dyn RetryStrategyInterface,
    ) -> bool {
        Self::decide_from_exception(e)
            .unwrap_or_else(|| retry_strategy.is_retryable(envelope, Some(e)))
    }

    /// `RetryDecider::decideFromException($e)`: `true` when the
    /// exception forces a retry, `false` when it forbids one, `None` when
    /// the retry strategy decides.
    pub fn decide_from_exception(e: &Throwable) -> Option<bool> {
        if forces_retry(e) {
            return Some(true);
        }

        // if one or more nested Exceptions is an instance of RecoverableExceptionInterface we should retry
        // if ALL nested Exceptions are an instance of UnrecoverableExceptionInterface we should not retry
        if let Some(failed) = downcast::<HandlerFailedException>(e) {
            let mut should_not_retry = true;
            for (_, nested_exception) in failed.get_wrapped_exceptions(None, false) {
                if forces_retry(&nested_exception) {
                    return Some(true);
                }

                if !nested_exception.is_a(UNRECOVERABLE_EXCEPTION_INTERFACE) {
                    should_not_retry = false;
                    break;
                }
            }
            if should_not_retry {
                return Some(false);
            }
        }

        e.is_a(UNRECOVERABLE_EXCEPTION_INTERFACE).then_some(false)
    }

    /// `RetryDecider::getDelayFromException($e)`: the milliseconds that
    /// the exception asks to wait before a retry. When several handlers
    /// failed, the shortest delay wins.
    pub fn get_delay_from_exception(e: &Throwable) -> Option<i64> {
        let mut delay = retry_delay(e);
        if let Some(failed) = downcast::<HandlerFailedException>(e) {
            for (_, nested_exception) in failed.get_wrapped_exceptions(None, false) {
                let Some(retry_delay) = retry_delay(&nested_exception).filter(|d| *d >= 0) else {
                    continue;
                };
                if retry_delay < delay.unwrap_or(i64::MAX) {
                    delay = Some(retry_delay);
                }
            }
        }
        delay
    }
}
