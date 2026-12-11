//! Port of Symfony\Component\Messenger\Middleware\HandleMessageMiddleware.php:
//! calls the message's handlers and stamps what they returned.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/HandleMessageMiddleware.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, Object, PhpString, Value};
use psr_log::{LoggerInterface, context};
use symfony_clock::SharedClock;

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, Result, Throwable,
};
use crate::handler::{Acknowledger, HandlerDescriptor, HandlerFn, HandlersLocatorInterface};
use crate::stamp::{
    AckStamp, FlushBatchHandlersStamp, HandledStamp, HandlerArgumentsStamp, NoAutoAckStamp, Stamp,
    stamp, stamp_as,
};

/// `HandleMessageMiddleware`.
pub struct HandleMessageMiddleware {
    handlers_locator: Arc<dyn HandlersLocatorInterface>,
    allow_no_handlers: bool,
    clock: Option<SharedClock>,
    logger: Option<Arc<dyn LoggerInterface + Send + Sync>>,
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
            logger: None,
        }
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

    /// `callHandler()`.
    fn call_handler(
        handler: &HandlerFn,
        message: &Object,
        ack: Option<&Arc<Acknowledger>>,
        arguments_stamp: Option<&HandlerArgumentsStamp>,
    ) -> Result<Value> {
        let mut arguments = vec![Value::Object(Arc::clone(message))];
        if let Some(ack) = ack {
            arguments.push(Value::Object(Arc::clone(ack) as Object));
        }
        if let Some(stamp) = arguments_stamp {
            arguments.extend(stamp.get_additional_arguments().values().cloned());
        }
        handler(&arguments)
    }

    /// One handler: the new envelope, or what the handler threw.
    fn handle_one(
        &self,
        envelope: &mut Envelope,
        descriptor: &HandlerDescriptor,
        message: &Object,
        handled_stamps: &Arc<Mutex<Vec<Stamp>>>,
        class: &str,
        last_ack: &mut Option<Arc<Acknowledger>>,
    ) -> Result<()> {
        let handler = descriptor.get_handler();
        let arguments_stamp =
            envelope.last_of::<HandlerArgumentsStamp>(HandlerArgumentsStamp::CLASS);
        let mut ack_pending = false;
        let ack_stamp = envelope.last_of::<AckStamp>(AckStamp::CLASS);
        let result = match (descriptor.get_batch_handler(), ack_stamp) {
            (Some(batch_handler), Some(ack_stamp)) => {
                let handled_before = handled_stamps
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .len();
                let ack_envelope = envelope.clone();
                let ack_descriptor = descriptor.clone();
                let ack_handled = Arc::clone(handled_stamps);
                let ack = Arc::new(Acknowledger::new(
                    batch_handler.debug_type(),
                    Some(Box::new(move |e: Option<Throwable>, result: Value| {
                        let (envelope, e) = match e {
                            Some(e) => {
                                // a retry must skip the handlers that succeeded after this batch handler
                                let later: Vec<Stamp> = ack_handled
                                    .lock()
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .iter()
                                    .skip(handled_before)
                                    .cloned()
                                    .collect();
                                let envelope = ack_envelope.with(later);
                                let failed = HandlerFailedException::new(
                                    envelope.clone(),
                                    vec![(Key::Str(PhpString::from(ack_descriptor.get_name())), e)],
                                );
                                (envelope, Some(failed.into_throwable()))
                            }
                            None => (
                                ack_envelope.with_stamp(HandledStamp::from_descriptor(
                                    &ack_descriptor,
                                    result,
                                )),
                                None,
                            ),
                        };
                        ack_stamp.ack(envelope, e)
                    })),
                    self.clock.clone(),
                ));
                *last_ack = Some(Arc::clone(&ack));
                let result =
                    Self::call_handler(handler, message, Some(&ack), arguments_stamp.as_ref())?;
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
            _ => Self::call_handler(handler, message, None, arguments_stamp.as_ref())?,
        };
        let handled_stamp = HandledStamp::from_descriptor(descriptor, result);
        let handler_name = handled_stamp.get_handler_name().to_owned();
        let handled_stamp = stamp(handled_stamp);
        *envelope = envelope.with([Arc::clone(&handled_stamp)]);
        if !ack_pending {
            handled_stamps
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(handled_stamp);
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
        Ok(())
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

        for descriptor in self.handlers_locator.get_handlers(&envelope) {
            // a flush dispatch never runs handlers, since the envelope of a failed message can miss the stamps of the handlers that succeeded
            if envelope.last(FlushBatchHandlersStamp::CLASS).is_some()
                || Self::message_has_already_been_handled(&envelope, &descriptor)
            {
                already_handled = true;
                continue;
            }
            handled_any = true;
            if let Err(e) = self.handle_one(
                &mut envelope,
                &descriptor,
                &message,
                &handled_stamps,
                &class,
                &mut last_ack,
            ) {
                set_exception(&mut exceptions, &descriptor.get_name(), e);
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
        // `Acknowledger::__destruct()` throws when no batch handler holds
        // the acknowledger and it was never called.
        if let Some(ack) = last_ack
            && let Some(ack) = Arc::into_inner(ack)
        {
            ack.destruct()?;
        }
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
