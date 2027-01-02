//! Port of Symfony\Component\Messenger\Transport\Sync: a transport that
//! handles messages at once, on the bus.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Sync/SyncTransport.php Transport/Sync/SyncTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FilterError, filter_var,
};
use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use psr_log::{Context, ContextValue, LoggerInterface};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};

use super::receiver::ReceiverInterface;
use super::sender::{Sender, SenderInterface};
use super::serialization::SerializerInterface;
use super::{Transport, TransportFactoryInterface, TransportInterface};
use crate::Envelope;
use crate::container::ContainerInterface;
use crate::event::{SyncMessageFailedEvent, SyncMessageRetryingEvent};
use crate::exception::{
    DelayedMessageHandlingException, ExceptionClass, MessengerException, Result, Throwable,
    ThrowableError, downcast, envelope_of, from_dispatcher_error,
};
use crate::failure::FailureMessageDispatcher;
use crate::message_bus::MessageBusInterface;
use crate::retry::{RetryDecider, RetryStrategyInterface};
use crate::stamp::{
    DelayStamp, DispatchOnFailureStamp, ErrorDetailsStamp, HandledStamp, ReceivedStamp,
    RedeliveryStamp, SentStamp, SentToFailureTransportStamp, Stamp, TrustStamp, stamp,
};

/// `SyncTransport`: `send()` dispatches the message on the bus as a
/// received message.
///
/// With a retry strategy, a failed message is handled again right away, as
/// many times as the strategy allows. The delays of the strategy are not
/// honored: the transport runs inside the calling process and cannot wait
/// between attempts.
///
/// With a failure sender, a message that still fails is sent to it instead
/// of throwing, and the returned envelope then carries a
/// `SentToFailureTransportStamp`. A message with a `DispatchOnFailureStamp`
/// is sent to it only when its failure message cannot be dispatched:
/// otherwise the returned envelope carries the `ErrorDetailsStamp` of the
/// failure.
pub struct SyncTransport {
    message_bus: Arc<dyn MessageBusInterface>,
    retry_strategy: Option<Arc<dyn RetryStrategyInterface>>,
    failure_sender: Option<Sender>,
    event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    logger: Option<Arc<dyn LoggerInterface + Send + Sync>>,
}

impl SyncTransport {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Transport\\Sync\\SyncTransport";

    /// `new SyncTransport($messageBus)`.
    pub const fn new(message_bus: Arc<dyn MessageBusInterface>) -> Self {
        Self {
            message_bus,
            retry_strategy: None,
            failure_sender: None,
            event_dispatcher: None,
            logger: None,
        }
    }

    /// `$retryStrategy`.
    #[must_use]
    pub fn with_retry_strategy(mut self, retry_strategy: Arc<dyn RetryStrategyInterface>) -> Self {
        self.retry_strategy = Some(retry_strategy);
        self
    }

    /// `$failureSender`.
    #[must_use]
    pub fn with_failure_sender(mut self, failure_sender: Sender) -> Self {
        self.failure_sender = Some(failure_sender);
        self
    }

    /// `$eventDispatcher`: gets a `SyncMessageFailedEvent` for each failed
    /// attempt and a `SyncMessageRetryingEvent` before each new attempt.
    #[must_use]
    pub fn with_event_dispatcher(
        mut self,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
    ) -> Self {
        self.event_dispatcher = Some(event_dispatcher);
        self
    }

    /// `$logger`.
    #[must_use]
    pub fn with_logger(mut self, logger: Arc<dyn LoggerInterface + Send + Sync>) -> Self {
        self.logger = Some(logger);
        self
    }

    fn dispatch_event(&self, event: &mut dyn EventObject) -> Result<()> {
        if let Some(dispatcher) = &self.event_dispatcher {
            dispatcher
                .dispatch(event, None)
                .map_err(from_dispatcher_error)?;
        }
        Ok(())
    }

    /// What happens to a message that is not handled again.
    fn fail(
        &self,
        failure_sender: &Sender,
        envelope: &Envelope,
        alias: &str,
        retry_count: i64,
        e: &Throwable,
    ) -> Result<Envelope> {
        let error_details_stamp = ErrorDetailsStamp::create(e);

        if envelope.last(DispatchOnFailureStamp::CLASS).is_some()
            && let Some(logger) = &self.logger
        {
            logger.critical(
                "Error thrown while handling message {class}. Dispatching its failure message after {retryCount} retries. Error: \"{error}\"",
                error_context(envelope, retry_count, e),
            );
        }

        if FailureMessageDispatcher::dispatch(
            self.message_bus.as_ref(),
            self.logger.as_deref().map(|logger| logger as _),
            envelope,
            e,
        ) {
            return Ok(envelope.with_stamp(error_details_stamp));
        }

        if let Some(logger) = &self.logger {
            logger.critical(
                "Error thrown while handling message {class}. Sending to the failure transport after {retryCount} retries. Error: \"{error}\"",
                error_context(envelope, retry_count, e),
            );
        }

        failure_sender.send(envelope.with([
            stamp(SentToFailureTransportStamp::new(alias)),
            stamp(DelayStamp::new(0)),
            stamp(RedeliveryStamp::new(0, None)),
            stamp(error_details_stamp),
        ]))
    }
}

/// `$context + ['retryCount' => ..., 'error' => ..., 'exception' => $e]`.
fn error_context(envelope: &Envelope, retry_count: i64, e: &Throwable) -> Context {
    vec![
        (
            "class".to_owned(),
            ContextValue::from(envelope.message_class()),
        ),
        (
            "retryCount".to_owned(),
            ContextValue::from(Value::Int(retry_count)),
        ),
        (
            "error".to_owned(),
            ContextValue::from(Value::String(e.message())),
        ),
        (
            "exception".to_owned(),
            ContextValue::Exception(Arc::new(ThrowableError(Arc::clone(e)))),
        ),
    ]
}

fn invalid_argument(message: &str) -> crate::exception::Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into()
}

impl ReceiverInterface for SyncTransport {
    fn is_sync_transport(&self) -> bool {
        true
    }

    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Err(invalid_argument(
            "You cannot receive messages from the Messenger SyncTransport.",
        ))
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Err(invalid_argument(
            "You cannot call ack() on the Messenger SyncTransport.",
        ))
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Err(invalid_argument(
            "You cannot call reject() on the Messenger SyncTransport.",
        ))
    }
}

impl SenderInterface for SyncTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let alias = envelope.last_of::<SentStamp>(SentStamp::CLASS).map_or_else(
            || "sync".to_owned(),
            |sent| match sent.get_sender_alias() {
                Some(alias) if !alias.is_empty() && alias != "0" => alias.clone(),
                _ => sent.get_sender_class().clone(),
            },
        );

        let mut retry_count = RedeliveryStamp::get_retry_count_from_envelope(&envelope);
        let mut envelope = envelope;
        if envelope.last(TrustStamp::CLASS).is_none()
            && envelope.last(ReceivedStamp::CLASS).is_none()
        {
            // the ReceivedStamp added below must not hide that the envelope
            // was dispatched in this process
            envelope = envelope.with_stamp(TrustStamp::trusted());
        }

        loop {
            let received_stamp: Stamp = stamp(ReceivedStamp::new(alias.clone()));
            let e = match self.message_bus.dispatch(
                envelope.with([Arc::clone(&received_stamp)]).into_object(),
                Vec::new(),
            ) {
                Ok(envelope) => return Ok(envelope),
                Err(e) => e,
            };

            if let Some(handled) = envelope_of(&e) {
                // keep the stamps added while handling, so that a retry
                // skips the handlers that succeeded, and the ReceivedStamp
                // of a message that came from another transport, which tells
                // it wasn't dispatched in this process
                let stamps = handled
                    .all()
                    .iter()
                    .flat_map(|(_, stamps)| stamps)
                    .filter(|stamp| !Arc::ptr_eq(stamp, &received_stamp))
                    .cloned()
                    .collect();
                envelope = Envelope::new(Arc::clone(handled.get_message()), stamps);
            }

            if downcast::<DelayedMessageHandlingException>(&e).is_some() {
                // a retry must run the handlers again, so that they dispatch the delayed messages that failed again
                envelope = envelope.without_all(HandledStamp::CLASS);
            }

            // a forced retry is bounded by the strategy too: without a wait
            // between attempts, an unbounded retry would loop in place until
            // the failure goes away
            let should_retry = self.retry_strategy.as_ref().is_some_and(|strategy| {
                RetryDecider::decide_from_exception(&e) != Some(false)
                    && strategy.is_retryable(&envelope, Some(&e))
            });

            self.dispatch_event(&mut SyncMessageFailedEvent::new(
                envelope.clone(),
                alias.clone(),
                Arc::clone(&e),
                should_retry,
            ))?;

            if !should_retry {
                return match &self.failure_sender {
                    Some(sender) => self.fail(sender, &envelope, &alias, retry_count, &e),
                    None => Err(e),
                };
            }

            retry_count += 1;
            envelope = envelope.with_stamp(RedeliveryStamp::new(retry_count, None));
            if let Some(logger) = &self.logger {
                logger.warning(
                    "Error thrown while handling message {class}. Retrying #{retryCount} immediately. Error: \"{error}\"",
                    error_context(&envelope, retry_count, &e),
                );
            }
            self.dispatch_event(&mut SyncMessageRetryingEvent::new(
                envelope.clone(),
                alias.clone(),
            ))?;
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

impl TransportInterface for SyncTransport {}

/// `SyncTransportFactory`: `sync://` DSNs.
///
/// The `retry` and `failure_transport` boolean options, given in the DSN
/// query or in the transport options, enable the retry strategy and the
/// failure transport that are configured for the transport. Both locators
/// are keyed by transport name.
pub struct SyncTransportFactory {
    message_bus: Arc<dyn MessageBusInterface>,
    retry_strategy_locator: Option<Arc<dyn ContainerInterface<dyn RetryStrategyInterface>>>,
    failure_sender_locator: Option<Arc<dyn ContainerInterface<dyn SenderInterface>>>,
    event_dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    logger: Option<Arc<dyn LoggerInterface + Send + Sync>>,
}

impl SyncTransportFactory {
    /// `new SyncTransportFactory($messageBus)`.
    pub const fn new(message_bus: Arc<dyn MessageBusInterface>) -> Self {
        Self {
            message_bus,
            retry_strategy_locator: None,
            failure_sender_locator: None,
            event_dispatcher: None,
            logger: None,
        }
    }

    /// `$retryStrategyLocator`.
    #[must_use]
    pub fn with_retry_strategy_locator(
        mut self,
        locator: Arc<dyn ContainerInterface<dyn RetryStrategyInterface>>,
    ) -> Self {
        self.retry_strategy_locator = Some(locator);
        self
    }

    /// `$failureSenderLocator`.
    #[must_use]
    pub fn with_failure_sender_locator(
        mut self,
        locator: Arc<dyn ContainerInterface<dyn SenderInterface>>,
    ) -> Self {
        self.failure_sender_locator = Some(locator);
        self
    }

    /// `$eventDispatcher`.
    #[must_use]
    pub fn with_event_dispatcher(
        mut self,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
    ) -> Self {
        self.event_dispatcher = Some(event_dispatcher);
        self
    }

    /// `$logger`.
    #[must_use]
    pub fn with_logger(mut self, logger: Arc<dyn LoggerInterface + Send + Sync>) -> Self {
        self.logger = Some(logger);
        self
    }
}

/// `$locator?->has($name)` and `$locator->get($name)`.
fn locate<T: ?Sized>(
    locator: Option<&Arc<dyn ContainerInterface<T>>>,
    name: &str,
) -> Option<Arc<T>> {
    locator
        .filter(|locator| locator.has(name))
        .and_then(|locator| locator.get(name))
}

fn parse_boolean(options: &PhpArray, option: &str, name: &str) -> Result<bool> {
    let value = match options.get(&option.into()) {
        None | Some(Value::Null) => return Ok(false),
        Some(value) => value,
    };
    match filter_var(
        value,
        FILTER_VALIDATE_BOOL,
        &Value::Int(FILTER_NULL_ON_FAILURE),
    ) {
        Ok(Value::Bool(value)) => Ok(value),
        Ok(_) => Err(invalid_argument(&format!(
            "The \"{option}\" option of the \"{name}\" transport must be a boolean."
        ))),
        Err(FilterError::Thrown(thrown)) => Err(Arc::new(thrown)),
        Err(FilterError::Unsupported(unsupported)) => {
            Err(invalid_argument(&unsupported.to_string()))
        }
    }
}

impl TransportFactoryInterface for SyncTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        _serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        let mut options = options.clone();
        if let Some((_, query)) = dsn.split_once('?') {
            options.union(&php2rs_compatibility_tools::value::vars::parse_str(
                query.trim_start_matches('?').as_bytes(),
            ));
        }

        let name = match options.get(&"transport_name".into()) {
            None | Some(Value::Null) => "sync".to_owned(),
            Some(name) => ops::to_string(name)
                .map_err(|thrown| Arc::new(thrown) as Throwable)?
                .to_string_lossy()
                .into_owned(),
        };

        let mut transport = SyncTransport::new(Arc::clone(&self.message_bus));
        if parse_boolean(&options, "retry", &name)? {
            transport.retry_strategy = Some(
                locate(self.retry_strategy_locator.as_ref(), &name).ok_or_else(|| {
                    invalid_argument(&format!(
                        "The \"retry\" option is enabled on the \"{name}\" transport but no retry strategy is configured for it."
                    ))
                })?,
            );
        }
        if parse_boolean(&options, "failure_transport", &name)? {
            transport.failure_sender = Some(
                locate(self.failure_sender_locator.as_ref(), &name).ok_or_else(|| {
                    invalid_argument(&format!(
                        "The \"failure_transport\" option is enabled on the \"{name}\" transport but no failure transport is configured for it."
                    ))
                })?,
            );
        }
        transport
            .event_dispatcher
            .clone_from(&self.event_dispatcher);
        transport.logger.clone_from(&self.logger);

        Ok(Arc::new(transport))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("sync://")
    }
}
