//! The run-time constructors of the early expiration services of
//! symfony/cache, which join its pools and symfony/messenger's buses:
//! `EarlyExpirationDispatcher`, the callback wrapper of a pool with an
//! `early_expiration_message_bus`, and `EarlyExpirationHandler`
//! (`cache.early_expiration_handler`). Both crates are dependencies of
//! this one only: symfony-cache does not depend on symfony-messenger.
//!
//! `EarlyExpirationMessage` and its `CacheItem` are declared to
//! messenger's `PhpSerializer`, so that a transport can store the message.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_cache::messenger::{
    EarlyExpirationBus, EarlyExpirationDispatcher, EarlyExpirationEnvelope, EarlyExpirationHandler,
    EarlyExpirationMessage, EarlyExpirationResult,
};
use symfony_cache::{CacheItem, CallbackWrapperObject};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::{Error, ErrorKind, Result, ReverseContainer};
use symfony_messenger::MessageBusInterface;
use symfony_messenger::dependency_injection::services::{
    HandlerObject, MESSAGE_BUS_INTERFACE, bus_of,
};
use symfony_messenger::exception::{Throwable, ThrowableError};
use symfony_messenger::stamp::HandledStamp;
use symfony_messenger::transport::serialization::classes;

/// `EarlyExpirationDispatcher::class`.
pub const EARLY_EXPIRATION_DISPATCHER: &str =
    "Symfony\\Component\\Cache\\Messenger\\EarlyExpirationDispatcher";
/// `EarlyExpirationHandler::class`.
pub const EARLY_EXPIRATION_HANDLER: &str =
    "Symfony\\Component\\Cache\\Messenger\\EarlyExpirationHandler";

/// A messenger bus as the dispatcher uses it.
struct Bus(Arc<dyn MessageBusInterface>);

impl EarlyExpirationBus for Bus {
    fn dispatch(
        &self,
        message: EarlyExpirationMessage,
    ) -> std::result::Result<EarlyExpirationEnvelope, psr_cache::Throwable> {
        let envelope = self
            .0
            .dispatch(Arc::new(message), Vec::new())
            .map_err(|error| Arc::new(ThrowableError(error)) as psr_cache::Throwable)?;
        let stamps = envelope.all_of(HandledStamp::CLASS);
        Ok(EarlyExpirationEnvelope {
            handled: !stamps.is_empty(),
            results: stamps
                .iter()
                .filter_map(|stamp| {
                    symfony_messenger::stamp::stamp_as::<HandledStamp>(stamp)?
                        .get_result()
                        .as_object()?
                        .downcast_ref::<EarlyExpirationResult>()
                        .cloned()
                })
                .collect(),
        })
    }
}

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn type_error(class: &str, position: i64, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
    )
}

/// The `reverse_container` argument of `class`.
fn reverse_container(class: &str, arguments: &PhpArray, position: i64) -> Result<ReverseContainer> {
    let value = argument(arguments, position, "reverseContainer");
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<ReverseContainer>())
        .cloned()
        .ok_or_else(|| {
            type_error(
                class,
                position + 1,
                "reverseContainer",
                "Symfony\\Component\\DependencyInjection\\ReverseContainer",
                &value,
            )
        })
}

/// `new EarlyExpirationDispatcher($bus, $reverseContainer,
/// $callbackWrapper = null)`: the wrapper of a pool.
fn new_dispatcher(arguments: &PhpArray) -> Result<Value> {
    let class = EARLY_EXPIRATION_DISPATCHER;
    let bus_value = argument(arguments, 0, "bus");
    let bus = bus_of(&bus_value)
        .ok_or_else(|| type_error(class, 1, "bus", MESSAGE_BUS_INTERFACE, &bus_value))?;
    let wrapper = argument(arguments, 2, "callbackWrapper");
    let wrapper = CallbackWrapperObject::wrapper_of(&format!("{class}::__construct"), &wrapper)
        .map_err(|_| type_error(class, 3, "callbackWrapper", "?callable", &wrapper))?;
    let dispatcher = EarlyExpirationDispatcher::new(
        Arc::new(Bus(bus)),
        reverse_container(class, arguments, 1)?,
        wrapper,
    );
    Ok(CallbackWrapperObject::value(
        class,
        Some(dispatcher.into_callback_wrapper()),
    ))
}

/// What the handler throws, as messenger passes it on.
fn throwable(error: &psr_cache::Throwable) -> Throwable {
    match error.downcast_ref::<ThrowableError>() {
        Some(ThrowableError(throwable)) => Arc::clone(throwable),
        None => Arc::new(symfony_cache::abstract_adapter::to_thrown(error)),
    }
}

/// `new EarlyExpirationHandler($reverseContainer)`: a handler service
/// whose `__invoke($message)` gives the result, or `null`.
fn new_handler(arguments: &PhpArray) -> Result<Value> {
    let class = EARLY_EXPIRATION_HANDLER;
    let handler = EarlyExpirationHandler::new(reverse_container(class, arguments, 0)?);
    Ok(HandlerObject::value(
        class,
        Arc::new(move |arguments: &[Value]| {
            let message = arguments
                .first()
                .and_then(Value::as_object)
                .and_then(|object| object.downcast_ref::<EarlyExpirationMessage>());
            let Some(message) = message else {
                return Err(Arc::new(Thrown::new(
                    "TypeError",
                    format!(
                        "{class}::__invoke(): Argument #1 ($message) must be of type {}, {} given",
                        EarlyExpirationMessage::CLASS,
                        arguments
                            .first()
                            .map_or_else(|| "null".to_owned(), Value::debug_type)
                    ),
                    0,
                )) as Throwable);
            };
            handler
                .invoke(message)
                .map(|result| result.map_or(Value::Null, Value::new_object))
                .map_err(|error| throwable(&error))
        }),
    ))
}

/// Declares to `registry` the constructors of `EarlyExpirationDispatcher`
/// and `EarlyExpirationHandler`, and the message to `PhpSerializer`.
pub fn register_classes(registry: &mut ClassRegistry) {
    for (class, constructor) in [
        (
            EARLY_EXPIRATION_DISPATCHER,
            new_dispatcher as fn(&PhpArray) -> Result<Value>,
        ),
        (EARLY_EXPIRATION_HANDLER, new_handler),
    ] {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
    classes::register_class(CacheItem::CLASS, |properties| {
        CacheItem::from_properties(properties).map(|item| Arc::new(item) as Object)
    });
    classes::register_class(EarlyExpirationMessage::CLASS, |properties| {
        EarlyExpirationMessage::from_properties(properties)
            .map(|message| Arc::new(message) as Object)
    });
}
