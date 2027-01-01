//! Port of Symfony\Component\Messenger\Stamp\HandledStamp.php: what a
//! handler returned.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/HandledStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::simple::assign;
use super::{StampInterface, private_properties, stamp_instance_of};
use crate::handler::HandlerDescriptor;
use crate::transport::serialization::classes::{declared, uninitialized};

/// `HandledStamp`.
#[derive(Debug, Clone, PartialEq)]
pub struct HandledStamp {
    result: Value,
    handler_name: String,
}

impl HandledStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\HandledStamp";

    /// `new HandledStamp($result, $handlerName)`.
    pub fn new(result: Value, handler_name: impl Into<String>) -> Self {
        Self {
            result,
            handler_name: handler_name.into(),
        }
    }

    /// `HandledStamp::fromDescriptor($handler, $result)`.
    pub fn from_descriptor(handler: &HandlerDescriptor, result: Value) -> Self {
        Self::new(result, handler.get_name())
    }

    /// `getResult()`.
    pub const fn get_result(&self) -> &Value {
        &self.result
    }

    /// `getHandlerName()`.
    pub fn get_handler_name(&self) -> &str {
        &self.handler_name
    }
}

impl HandledStamp {
    /// The stamp `unserialize()` rebuilds: `mixed $result`,
    /// `string $handlerName`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError`, or an `Error` when the data did not set one.
    pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let (mut result, mut handler_name) = (None, None);
        for (name, value) in declared(properties, Self::CLASS) {
            match name.as_str() {
                "result" => result = Some(value),
                "handlerName" => {
                    handler_name = Some(assign::<String>(Self::CLASS, "handlerName", &value)?);
                }
                _ => {}
            }
        }
        Ok(Self::new(
            result.ok_or_else(|| uninitialized(Self::CLASS, "result"))?,
            handler_name.ok_or_else(|| uninitialized(Self::CLASS, "handlerName"))?,
        ))
    }
}

impl PhpObject for HandledStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn methods(&self) -> Vec<String> {
        crate::stamp::getter_names(self)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        crate::stamp::call_getter(self, name)
    }

    fn properties(&self) -> PhpArray {
        private_properties(
            Self::CLASS,
            vec![
                ("result", self.result.clone()),
                ("handlerName", Value::from(self.handler_name.as_str())),
            ],
        )
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, false)
    }
}

impl StampInterface for HandledStamp {}
