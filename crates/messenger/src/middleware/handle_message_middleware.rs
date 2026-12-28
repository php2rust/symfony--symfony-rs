//! Port of Symfony\Component\Messenger\Middleware\HandleMessageMiddleware.php:
//! calls the message's handlers and stamps what they returned.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/HandleMessageMiddleware.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, Object, PhpString, Value};
use psr_log::{LoggerInterface, context};
use symfony_clock::SharedClock;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::event::{HandlerFailureEvent, HandlerStartingEvent, HandlerSuccessEvent};
use crate::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, Result, Throwable,
    from_dispatcher_error,
};
use crate::handler::{Acknowledger, HandlerDescriptor, HandlersLocatorInterface};
use crate::stamp::{
    AckStamp, FlushBatchHandlersStamp, HandledStamp, HandlerArgumentsStamp, NoAutoAckStamp, Stamp,
    TrustStamp, stamp, stamp_as,
};

/// `HandleMessageMiddleware`.
pub struct HandleMessageMiddleware {
    handlers_locator: Arc<dyn HandlersLocatorInterface>,
    allow_no_handlers: bool,
    clock: Option<SharedClock>,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    logger: Option<Arc<dyn LoggerInterface + Send + Sync>>,
}

/// `$dispatcher?->dispatch($event)`.
fn dispatch(
    dispatcher: Option<&Arc<dyn EventDispatcherInterface>>,
    mut event: impl EventObject,
) -> Result<()> {
    if let Some(dispatcher) = dispatcher {
        dispatcher
            .dispatch(&mut event, None)
            .map_err(from_dispatcher_error)?;
    }
    Ok(())
}

impl HandleMessageMiddleware {
    /// `new HandleMessageMiddleware($handlersLocator, $allowNoHandlers, $clock)`.
    pub fn new(
        handlers_locator: Arc<dyn HandlersLocatorInterface>,
        allow_no_handlers: bool,
        clock: Option<SharedClock>,
    ) -> Self {
        Self {
            handlers_locator,
            allow_no_handlers,
            clock,
            dispatcher: None,
            logger: None,
        }
    }

    /// The same with `$dispatcher`.
    #[must_use]
    pub fn with_event_dispatcher(
        mut self,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        self.dispatcher = dispatcher;
        self
    }

    /// `setLogger($logger)`.
    pub fn set_logger(&mut self, logger: Arc<dyn LoggerInterface + Send + Sync>) {
        self.logger = Some(logger);
    }

    /// `messageHasAlreadyBeenHandled()`.
    fn message_has_already_been_handled(
        envelope: &Envelope,
        descriptor: &HandlerDescriptor,
    ) -> bool {
        let name = descriptor.get_name();
        envelope
            .all_of(HandledStamp::CLASS)
            .iter()
            .filter_map(stamp_as::<HandledStamp>)
            .any(|stamp| stamp.get_handler_name() == name)
    }

    /// `callHandler($handlerDescriptor, $envelope, $ack)`. The arguments of
    /// the stamp parameters go to their positions. A parameter that PHP
    /// leaves to its default value before a later one gets `null`: the
    /// handler gives it its default.
    fn call_handler(
        descriptor: &HandlerDescriptor,
        envelope: &Envelope,
        ack: Option<&Arc<Acknowledger>>,
    ) -> Result<Value> {
        let mut arguments = vec![Value::Object(Arc::clone(envelope.get_message()))];
        if let Some(ack) = ack {
            arguments.push(Value::Object(Arc::clone(ack) as Object));
        }
        let mut names = Vec::new();
        if let Some(stamp) = envelope.last_of::<HandlerArgumentsStamp>(HandlerArgumentsStamp::CLASS)
        {
            for (key, value) in stamp.get_additional_arguments() {
                if let Key::Str(name) = key {
                    names.push(name.clone());
                }
                arguments.push(value.clone());
            }
        }

        let given = arguments.len();
        for parameter in descriptor.get_stamp_parameters() {
            let position = parameter.position;
            if position < given
                || names
                    .iter()
                    .any(|name| name.as_bytes() == parameter.name.as_bytes())
            {
                continue;
            }

            let argument = if parameter.class == Envelope::CLASS {
                Value::Object(envelope.clone().into_object())
            } else if let Some(stamp) = envelope.last(&parameter.class) {
                Value::Object(stamp as Object)
            } else if parameter.has_default {
                continue;
            } else if parameter.allows_null {
                Value::Null
            } else {
                return Err(MessengerException::new(
                    ExceptionClass::Logic,
                    format!(
                        "Handler \"{}\" requires a \"{}\" stamp for argument \"${}\", but the envelope carries none.",
                        descriptor.get_name(),
                        parameter.class,
                        parameter.name
                    ),
                )
                .into());
            };
            if arguments.len() <= position {
                arguments.resize(position + 1, Value::Null);
            }
            arguments[position] = argument;
        }

        (descriptor.get_handler())(&arguments)
    }

    /// Refuses a handler that requires a signature for a message that is
    /// not trusted, and warns for one that no transport verified.
    fn check_signature(
        envelope: &Envelope,
        descriptor: &HandlerDescriptor,
        class: &str,
    ) -> Result<()> {
        if !descriptor.get_option("sign").is_truthy() || TrustStamp::is_envelope_trusted(envelope) {
            return Ok(());
        }

        let name = descriptor.get_name();
        if envelope.last(TrustStamp::CLASS).is_some() {
            return Err(MessengerException::new(
                ExceptionClass::InvalidMessageSignature,
                format!("Handler \"{name}\" requires a verified signature, but message \"{class}\" comes from data that was not verified."),
            )
            .into());
        }

        // transports that bypass the signing serializer add no TrustStamp
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/messenger",
            b"8.2",
            format!(
                "Handler \"{name}\" requires a signature, but message \"{class}\" comes from a transport that did not verify it. Handling such a message is deprecated, and the handler will refuse it in 9.0. Set the \"sign\" option of the transport to sign every message, or make the transport add \"{}::trusted()\" to the messages it creates in this process.",
                TrustStamp::CLASS
            )
            .as_bytes(),
        );
        Ok(())
    }

    /// The acknowledger of one batch handler.
    fn acknowledger(
        &self,
        envelope: &Envelope,
        descriptor: &HandlerDescriptor,
        handler_class: String,
        ack_stamp: AckStamp,
        handled_stamps: &Arc<Mutex<Vec<Stamp>>>,
    ) -> Acknowledger {
        let handled_before = lock(handled_stamps).len();
        let envelope = envelope.clone();
        let handled_stamps = Arc::clone(handled_stamps);
        let dispatcher = self.dispatcher.clone();
        let flush_stamp = ack_stamp.clone();
        let flush_descriptor = descriptor.clone();
        let descriptor = descriptor.clone();
        Acknowledger::new(
            handler_class,
            Some(Box::new(move |e: Option<Throwable>, result: Value| {
                let Some(e) = e else {
                    let envelope =
                        envelope.with_stamp(HandledStamp::from_descriptor(&descriptor, result));
                    dispatch(
                        dispatcher.as_ref(),
                        HandlerSuccessEvent::new(envelope.clone(), descriptor.clone()),
                    )?;
                    return ack_stamp.ack(envelope, None);
                };

                dispatch(
                    dispatcher.as_ref(),
                    HandlerFailureEvent::new(envelope.clone(), descriptor.clone(), Arc::clone(&e)),
                )?;
                // a retry must skip the handlers that succeeded after this batch handler
                // a nack sent during the dispatch must not wait for them, since outer middlewares may undo their work
                let later: Vec<Stamp> = lock(&handled_stamps)
                    .iter()
                    .skip(handled_before)
                    .cloned()
                    .collect();
                let envelope = envelope.with(later);
                let failed = HandlerFailedException::new(
                    envelope.clone(),
                    vec![(Key::Str(PhpString::from(descriptor.get_name())), e)],
                );
                ack_stamp.ack(envelope, Some(failed.into_throwable()))
            })),
            self.clock.clone(),
        )
        .with_defer_flush(Box::new(move || flush_stamp.defer_flush(&flush_descriptor)))
    }

    /// Runs one handler; the envelope gets its stamps. Gives whether the
    /// outcome waits for the batch.
    fn handle_one(
        &self,
        envelope: &mut Envelope,
        descriptor: &HandlerDescriptor,
        handled_stamps: &Arc<Mutex<Vec<Stamp>>>,
        class: &str,
        last_ack: &mut Option<Arc<Acknowledger>>,
    ) -> Result<bool> {
        Self::check_signature(envelope, descriptor, class)?;

        let mut ack_pending = false;
        let ack_stamp = envelope.last_of::<AckStamp>(AckStamp::CLASS);
        let result = match (descriptor.get_batch_handler(), ack_stamp) {
            (Some(batch_handler), Some(ack_stamp)) => {
                let ack = Arc::new(self.acknowledger(
                    envelope,
                    descriptor,
                    batch_handler.debug_type(),
                    ack_stamp,
                    handled_stamps,
                ));
                *last_ack = Some(Arc::clone(&ack));
                let result = Self::call_handler(descriptor, envelope, Some(&ack))?;
                let size = match &result {
                    Value::Int(size) if *size >= 0 => None,
                    Value::Int(size) => Some(size.to_string()),
                    other => Some(other.debug_type()),
                };
                if let Some(returned) = size {
                    return Err(MessengerException::new(
                        ExceptionClass::Logic,
                        format!(
                            "A handler implementing BatchHandlerInterface must return the size of the current batch as a positive integer, \"{returned}\" returned from \"{}\".",
                            batch_handler.debug_type()
                        ),
                    )
                    .into());
                }
                if !ack.is_acknowledged() {
                    ack_pending = true;
                    *envelope = envelope.with_stamp(NoAutoAckStamp::new(descriptor.clone()));
                    result
                } else if let Some(error) = ack.get_error() {
                    return Err(error);
                } else {
                    ack.get_result()
                }
            }
            _ => Self::call_handler(descriptor, envelope, None)?,
        };
        let handled_stamp = HandledStamp::from_descriptor(descriptor, result);
        let handler_name = handled_stamp.get_handler_name().to_owned();
        let handled_stamp = stamp(handled_stamp);
        *envelope = envelope.with([Arc::clone(&handled_stamp)]);
        if !ack_pending {
            lock(handled_stamps).push(handled_stamp);
        }
        if let Some(logger) = &self.logger {
            logger.info(
                "Message {class} handled by {handler}",
                context([
                    ("class", Value::from(class)),
                    ("handler", Value::from(handler_name)),
                ]),
            );
        }
        Ok(ack_pending)
    }
}

fn lock(stamps: &Mutex<Vec<Stamp>>) -> MutexGuard<'_, Vec<Stamp>> {
    stamps.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `Acknowledger::__destruct()`: throws when no batch handler holds the
/// acknowledger and it was never called.
fn release(ack: Option<Arc<Acknowledger>>) -> Result<()> {
    match ack.and_then(Arc::into_inner) {
        Some(ack) => ack.destruct(),
        None => Ok(()),
    }
}

impl MiddlewareInterface for HandleMessageMiddleware {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Messenger\\Middleware\\HandleMessageMiddleware".to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let mut handled_any = false;
        let message = Arc::clone(envelope.get_message());
        let class = message.class().to_owned();
        let mut exceptions: Vec<(Key, Throwable)> = Vec::new();
        let mut already_handled = false;
        let handled_stamps: Arc<Mutex<Vec<Stamp>>> = Arc::default();
        // PHP's `$ack`: the last acknowledger, destructed when `handle()`
        // returns.
        let mut last_ack: Option<Arc<Acknowledger>> = None;

        for descriptor in self.handlers_locator.get_handlers(&envelope)? {
            // a flush dispatch never runs handlers, since the envelope of a failed message can miss the stamps of the handlers that succeeded
            if envelope.last(FlushBatchHandlersStamp::CLASS).is_some()
                || Self::message_has_already_been_handled(&envelope, &descriptor)
            {
                already_handled = true;
                continue;
            }
            handled_any = true;

            dispatch(
                self.dispatcher.as_ref(),
                HandlerStartingEvent::new(envelope.clone(), descriptor.clone()),
            )?;

            release(last_ack.take())?;

            let outcome = self.handle_one(
                &mut envelope,
                &descriptor,
                &handled_stamps,
                &class,
                &mut last_ack,
            );
            if let Err(e) = &outcome {
                set_exception(&mut exceptions, &descriptor.get_name(), Arc::clone(e));
            }

            // a batch handler resolves its outcome through the acknowledger, at flush time
            // at the earliest, and the event is then dispatched by the callback above
            if last_ack.as_ref().is_none_or(|ack| !ack.is_acknowledged()) {
                match outcome {
                    Err(e) => dispatch(
                        self.dispatcher.as_ref(),
                        HandlerFailureEvent::new(envelope.clone(), descriptor, e),
                    )?,
                    Ok(false) => dispatch(
                        self.dispatcher.as_ref(),
                        HandlerSuccessEvent::new(envelope.clone(), descriptor),
                    )?,
                    Ok(true) => {}
                }
            }
        }

        if let Some(flush) =
            envelope.last_of::<FlushBatchHandlersStamp>(FlushBatchHandlersStamp::CLASS)
        {
            for stamp in envelope.all_of(NoAutoAckStamp::CLASS) {
                let Some(stamp) = stamp_as::<NoAutoAckStamp>(stamp) else {
                    continue;
                };
                let descriptor = stamp.get_handler_descriptor();
                if let Some(handler) = descriptor.get_batch_handler()
                    && let Err(e) = handler.flush(*flush.force())
                {
                    set_exception(&mut exceptions, &descriptor.get_name(), e);
                }
            }
        }

        if !handled_any && !already_handled {
            if !self.allow_no_handlers {
                return Err(MessengerException::new(
                    ExceptionClass::NoHandlerForMessage,
                    format!("No handler for message \"{class}\"."),
                )
                .into());
            }
            if let Some(logger) = &self.logger {
                logger.info(
                    "No handler for message {class}",
                    context([("class", Value::from(class))]),
                );
            }
        }

        if !exceptions.is_empty() {
            return Err(HandlerFailedException::new(envelope, exceptions).into_throwable());
        }

        let envelope = stack.next().handle(envelope, stack)?;
        release(last_ack)?;
        Ok(envelope)
    }
}

/// `$exceptions[$name] = $e`.
fn set_exception(exceptions: &mut Vec<(Key, Throwable)>, name: &str, e: Throwable) {
    let key = Key::from_bytes(name.as_bytes());
    match exceptions.iter_mut().find(|(k, _)| *k == key) {
        Some((_, slot)) => *slot = e,
        None => exceptions.push((key, e)),
    }
}
