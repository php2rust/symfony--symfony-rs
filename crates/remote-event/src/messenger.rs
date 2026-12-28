//! `Messenger\ConsumeRemoteEventMessage` and its handler.
//!
//! Upstream: symfony/remote-event Messenger/ConsumeRemoteEventMessage.php Messenger/ConsumeRemoteEventHandler.php

mod throwable;

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use psr_container::ContainerInterface;
use symfony_messenger::exception::{Throwable, ThrowableError, thrown};
use symfony_messenger::handler::handler_descriptor::HandlerDescriptor;

pub use self::throwable::RemoteEventThrowable;
use crate::consumer::Consumer;
use crate::exception::{Exception, ExceptionClass};
use crate::remote_event::Event;

/// `ConsumeRemoteEventMessage`.
#[derive(Clone, Debug, PartialEq)]
pub struct ConsumeRemoteEventMessage {
    r#type: String,
    event: Event,
}

impl ConsumeRemoteEventMessage {
    /// `ConsumeRemoteEventMessage::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\RemoteEvent\\Messenger\\ConsumeRemoteEventMessage";

    /// `new ConsumeRemoteEventMessage($type, $event)`.
    pub fn new(r#type: impl Into<String>, event: impl Into<Event>) -> Self {
        Self {
            r#type: r#type.into(),
            event: event.into(),
        }
    }

    /// `getType()`.
    pub fn get_type(&self) -> &str {
        &self.r#type
    }

    /// `getEvent()`.
    pub fn get_event(&self) -> &Event {
        &self.event
    }
}

impl PhpObject for ConsumeRemoteEventMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let class = Self::CLASS;
        let mut array = PhpArray::new();
        array.insert(
            format!("\0{class}\0type").as_str(),
            Value::from(self.r#type.as_str()),
        );
        array.insert(
            format!("\0{class}\0event").as_str(),
            Value::Object(Arc::new(self.event.clone())),
        );
        array
    }
}

/// `ConsumeRemoteEventHandler`.
#[derive(Clone)]
pub struct ConsumeRemoteEventHandler {
    consumers: Arc<dyn ContainerInterface>,
}

impl fmt::Debug for ConsumeRemoteEventHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConsumeRemoteEventHandler")
            .finish_non_exhaustive()
    }
}

impl ConsumeRemoteEventHandler {
    /// `ConsumeRemoteEventHandler::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\RemoteEvent\\Messenger\\ConsumeRemoteEventHandler";

    /// `new ConsumeRemoteEventHandler($consumers)`.
    pub fn new(consumers: Arc<dyn ContainerInterface>) -> Self {
        Self { consumers }
    }

    /// `__invoke($message)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when no consumer is found for the type or the
    /// entry is not a consumer; what the container or the consumer throws.
    pub fn invoke(&self, message: &ConsumeRemoteEventMessage) -> Result<(), Throwable> {
        let r#type = message.get_type();
        if !self.consumers.has(r#type.as_bytes()) {
            return Err(RemoteEventThrowable::throwable(Exception::new(
                ExceptionClass::Logic,
                format!("Unable to find a consumer for message of type \"{type}\"."),
            )));
        }
        let consumer = self
            .consumers
            .get(r#type.as_bytes())
            .map_err(|error| container_throwable(&error))?;
        let Some(consumer) = consumer
            .as_object()
            .and_then(|object| object.downcast_ref::<Consumer>())
        else {
            return Err(RemoteEventThrowable::throwable(Exception::new(
                ExceptionClass::Logic,
                format!(
                    "The consumer \"{}\" for message of type \"{type}\" must implement \"{}\".",
                    debug_type(&consumer),
                    crate::consumer::CONSUMER_INTERFACE,
                ),
            )));
        };
        consumer
            .consumer()
            .consume(message.get_event())
            .map_err(RemoteEventThrowable::throwable)
    }

    /// The handler as a bus calls it (`[new ConsumeRemoteEventHandler(...)]`
    /// in a `HandlersLocator`). The handled result is `null`.
    pub fn descriptor(&self) -> HandlerDescriptor {
        let handler = self.clone();
        HandlerDescriptor::new(
            format!("{}::__invoke", Self::CLASS),
            Arc::new(move |arguments: &[Value]| {
                let message = arguments
                    .first()
                    .and_then(Value::as_object)
                    .and_then(|object| object.downcast_ref::<ConsumeRemoteEventMessage>())
                    .ok_or_else(|| {
                        thrown(
                            "TypeError",
                            format!(
                                "{}::__invoke(): Argument #1 ($message) must be of type {}",
                                Self::CLASS,
                                ConsumeRemoteEventMessage::CLASS
                            ),
                        )
                    })?;
                handler.invoke(message).map(|()| Value::Null)
            }),
            PhpArray::new(),
        )
    }
}

/// What a container throws, as messenger passes it on.
fn container_throwable(error: &psr_container::Throwable) -> Throwable {
    match error.downcast_ref::<ThrowableError>() {
        Some(ThrowableError(throwable)) => Arc::clone(throwable),
        None => thrown("Exception", error.to_string()),
    }
}

/// `get_debug_type($value)`.
fn debug_type(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(_) => "bool".to_owned(),
        Value::Int(_) => "int".to_owned(),
        Value::Float(_) => "float".to_owned(),
        Value::String(_) => "string".to_owned(),
        Value::Array(_) => "array".to_owned(),
        Value::Object(object) => object.class().to_owned(),
        Value::Resource(_) => "resource".to_owned(),
    }
}
