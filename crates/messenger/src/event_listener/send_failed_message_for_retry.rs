//! Port of `SendFailedMessageForRetryListener`: sends a failed message
//! back to its transport with a delay, when its retry strategy says so.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/SendFailedMessageForRetryListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_log::{Context, ContextValue, LoggerInterface};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::{SendFailedMessageToFailureTransportListener, subscriber};
use crate::Envelope;
use crate::container::ContainerInterface;
use crate::event::{WorkerMessageFailedEvent, WorkerMessageRetriedEvent};
use crate::exception::{
    ExceptionClass, MessengerException, Result, ThrowableError, from_dispatcher_error,
};
use crate::retry::{RetryDecider, RetryStrategyInterface};
use crate::stamp::{DelayStamp, RedeliveryStamp, SentForRetryStamp, Stamp};
use crate::transport::sender::SenderInterface;

/// `SendFailedMessageForRetryListener`.
pub struct SendFailedMessageForRetryListener {
    senders_locator: Arc<dyn ContainerInterface<dyn SenderInterface>>,
    retry_strategy_locator: Arc<dyn ContainerInterface<dyn RetryStrategyInterface>>,
    logger: Option<Arc<dyn LoggerInterface>>,
    event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    history_size: usize,
}

impl std::fmt::Debug for SendFailedMessageForRetryListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendFailedMessageForRetryListener")
            .field("history_size", &self.history_size)
            .finish_non_exhaustive()
    }
}

impl SendFailedMessageForRetryListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\SendFailedMessageForRetryListener";

    /// `new SendFailedMessageForRetryListener($sendersLocator,
    /// $retryStrategyLocator)`: no logger, no event dispatcher, a history
    /// of 10 stamps.
    pub fn new(
        senders_locator: Arc<dyn ContainerInterface<dyn SenderInterface>>,
        retry_strategy_locator: Arc<dyn ContainerInterface<dyn RetryStrategyInterface>>,
    ) -> Self {
        Self {
            senders_locator,
            retry_strategy_locator,
            logger: None,
            event_dispatcher: None,
            history_size: 10,
        }
    }

    /// The same with `$logger`.
    #[must_use]
    pub fn with_logger(mut self, logger: Option<Arc<dyn LoggerInterface>>) -> Self {
        self.logger = logger;
        self
    }

    /// The same with `$eventDispatcher`.
    #[must_use]
    pub fn with_event_dispatcher(
        mut self,
        event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        self.event_dispatcher = event_dispatcher;
        self
    }

    /// The same with `$historySize`.
    #[must_use]
    pub const fn with_history_size(mut self, history_size: usize) -> Self {
        self.history_size = history_size;
        self
    }

    /// `onMessageFailed($event)`.
    ///
    /// # Errors
    ///
    /// What the retry strategy, the sender or the event dispatcher
    /// throws; a `RuntimeException` when no sender has the receiver's
    /// name.
    pub fn on_message_failed(&self, event: &mut WorkerMessageFailedEvent) -> Result<()> {
        let retry_strategy = self.get_retry_strategy_for_transport(event.get_receiver_name());
        let envelope = event.get_envelope().clone();
        let throwable = Arc::clone(event.get_throwable());

        let message_context = || -> Context {
            vec![
                (
                    "class".to_owned(),
                    ContextValue::from(envelope.get_message().class()),
                ),
                (
                    "message_id".to_owned(),
                    ContextValue::from(crate::worker::message_id(&envelope)),
                ),
            ]
        };

        let should_retry = retry_strategy.as_ref().is_some_and(|strategy| {
            RetryDecider::should_retry(&throwable, &envelope, strategy.as_ref())
        });

        let mut retry_count = RedeliveryStamp::get_retry_count_from_envelope(&envelope);
        if let (true, Some(retry_strategy)) = (should_retry, &retry_strategy) {
            event.set_for_retry();

            retry_count += 1;

            let delay = match RetryDecider::get_delay_from_exception(&throwable) {
                Some(delay) => delay,
                None => retry_strategy.get_waiting_time(&envelope, Some(&throwable))?,
            };

            if let Some(logger) = &self.logger {
                let mut context = message_context();
                context.extend([
                    (
                        "retryCount".to_owned(),
                        ContextValue::from(Value::Int(retry_count)),
                    ),
                    ("delay".to_owned(), ContextValue::from(Value::Int(delay))),
                    (
                        "error".to_owned(),
                        ContextValue::Value(Value::String(throwable.message())),
                    ),
                    (
                        "exception".to_owned(),
                        ContextValue::Exception(Arc::new(ThrowableError(Arc::clone(&throwable)))),
                    ),
                ]);
                logger.warning(
                    "Error thrown while handling message {class}. Sending for retry #{retryCount} using {delay} ms delay. Error: \"{error}\"",
                    context,
                );
            }

            // add the delay and retry stamp info
            let retry_envelope = self.with_limited_history(
                envelope.clone(),
                vec![
                    Arc::new(DelayStamp::new(delay)),
                    Arc::new(RedeliveryStamp::new(retry_count, None)),
                ],
            );

            // re-send the message for retry
            let retry_envelope = self
                .get_sender_for_transport(event.get_receiver_name())?
                .send(retry_envelope)?;

            if let Some(dispatcher) = &self.event_dispatcher {
                let mut retried =
                    WorkerMessageRetriedEvent::new(retry_envelope, event.get_receiver_name());
                dispatcher
                    .dispatch(&mut retried, None)
                    .map_err(from_dispatcher_error)?;
            }
        } else if let Some(logger) = &self.logger {
            let mut context = message_context();
            context.extend([
                (
                    "retryCount".to_owned(),
                    ContextValue::from(Value::Int(retry_count)),
                ),
                (
                    "error".to_owned(),
                    ContextValue::Value(Value::String(throwable.message())),
                ),
                (
                    "exception".to_owned(),
                    ContextValue::Exception(Arc::new(ThrowableError(Arc::clone(&throwable)))),
                ),
            ]);
            logger.critical(
                "Error thrown while handling message {class}. Removing from transport after {retryCount} retries. Error: \"{error}\"",
                context,
            );
        }

        event.add_stamps([Arc::new(SentForRetryStamp::new(should_retry)) as Stamp]);
        Ok(())
    }

    /// `withLimitedHistory($envelope, ...$stamps)`: adds the stamps,
    /// keeping only the first and the last N stamps of each class.
    fn with_limited_history(&self, mut envelope: Envelope, stamps: Vec<Stamp>) -> Envelope {
        for stamp in stamps {
            let class = stamp.class().to_owned();
            let history = envelope.all_of(&class).to_vec();
            if history.len() < self.history_size {
                envelope = envelope.with([stamp]);
                continue;
            }

            // array_slice($history, -$historySize + 2): the last
            // historySize - 2 stamps (all of them when that is not negative).
            let keep = i64::try_from(self.history_size).unwrap_or(i64::MAX) - 2;
            let tail: &[Stamp] = match keep.cmp(&0) {
                std::cmp::Ordering::Greater => {
                    let keep = usize::try_from(keep).unwrap_or(usize::MAX);
                    &history[history.len().saturating_sub(keep)..]
                }
                std::cmp::Ordering::Equal => &history[..],
                std::cmp::Ordering::Less => {
                    let skip = usize::try_from(-keep).unwrap_or(usize::MAX);
                    &history[skip.min(history.len())..]
                }
            };

            let mut kept = vec![Arc::clone(&history[0])];
            kept.extend(tail.iter().cloned());
            kept.push(stamp);

            envelope = envelope.without_all(&class).with(kept);
        }

        envelope
    }

    fn get_retry_strategy_for_transport(
        &self,
        alias: &str,
    ) -> Option<Arc<dyn RetryStrategyInterface>> {
        if self.retry_strategy_locator.has(alias) {
            return self.retry_strategy_locator.get(alias);
        }

        None
    }

    fn get_sender_for_transport(&self, alias: &str) -> Result<Arc<dyn SenderInterface>> {
        if self.senders_locator.has(alias)
            && let Some(sender) = self.senders_locator.get(alias)
        {
            return Ok(sender);
        }

        Err(MessengerException::new(
            ExceptionClass::Runtime,
            format!(
                "Could not find sender \"{alias}\" based on the same receiver to send the failed message to for retry."
            ),
        )
        .into())
    }
}

subscriber!(SendFailedMessageForRetryListener, SendFailedMessageForRetryListener::CLASS, [
    // must have higher priority than SendFailedMessageToFailureTransportListener
    WorkerMessageFailedEvent => "onMessageFailed" => on_message_failed,
        keyed 100, before [SendFailedMessageToFailureTransportListener::CLASS], after [];
]);
