//! Port of Symfony\Component\Messenger\Stamp\HandledStamp.php: what a
//! handler returned.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/HandledStamp.php

use php_value::{PhpArray, PhpObject, Value};

use super::{StampInterface, private_properties, stamp_instance_of};
use crate::handler::HandlerDescriptor;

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

impl PhpObject for HandledStamp {
    fn class(&self) -> &str {
        Self::CLASS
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
