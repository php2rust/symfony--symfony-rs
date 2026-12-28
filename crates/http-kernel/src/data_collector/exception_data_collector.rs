//! Port of Symfony\Component\HttpKernel\DataCollector\ExceptionDataCollector.php.
//!
//! `FlattenException::createWithDataRepresentation()` is not ported (see
//! symfony-error-handler's `FlattenException`: Rust errors are not PHP
//! objects a `VarCloner` can clone), so the collected exception is
//! `FlattenException::createFromThrowable()`'s, without a data
//! representation.
//!
//! Upstream: symfony/http-kernel DataCollector/ExceptionDataCollector.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_error_handler::FlattenException;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

use super::{DataCollector, DataCollectorInterface};
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;
use crate::profiler::collector::optional_string;
use crate::template_getters;
use crate::throwable_object::ErrorView;

/// The collector's class.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\ExceptionDataCollector";

/// `ExceptionDataCollector`.
#[derive(Debug, Clone, Default)]
pub struct ExceptionDataCollector {
    base: DataCollector,
}

impl ExceptionDataCollector {
    /// `new ExceptionDataCollector()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The collector made again from its `__serialize()` data.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new();
        collector.base.unserialize(data);
        collector
    }

    /// `$this->data['exception']`, when set.
    fn exception(&self) -> Option<&FlattenException> {
        match &self.base.data {
            Value::Array(data) => data
                .get(&Key::from("exception"))?
                .as_object()?
                .downcast_ref::<FlattenException>(),
            _ => None,
        }
    }

    /// `hasException()`.
    pub fn has_exception(&self) -> bool {
        match &self.base.data {
            Value::Array(data) => data
                .get(&Key::from("exception"))
                .is_some_and(|e| !matches!(e, Value::Null)),
            _ => false,
        }
    }

    /// `getException()`: `None` where PHP reads an undefined key.
    pub fn get_exception(&self) -> Option<&FlattenException> {
        self.exception()
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> Option<PhpString> {
        self.exception().map(|e| e.get_message().clone())
    }

    /// `getCode()`: an int, or a string.
    pub fn get_code(&self) -> Option<Value> {
        self.exception().map(|e| e.get_code().clone())
    }

    /// `getStatusCode()`.
    pub fn get_status_code(&self) -> Option<i64> {
        self.exception().map(FlattenException::get_status_code)
    }

    /// `getTrace()`.
    pub fn get_trace(&self) -> Option<Vec<PhpArray>> {
        self.exception().map(|e| e.get_trace().to_vec())
    }
}

impl DataCollectorInterface for ExceptionDataCollector {
    fn collect(&mut self, _request: &Request, _response: &Response, exception: Option<&Throwable>) {
        if let Some(exception) = exception {
            let flattened = FlattenException::create_from_throwable(
                &ErrorView(&**exception),
                None,
                PhpArray::new(),
            );
            let mut data = PhpArray::new();
            data.insert("exception", Value::new_object(flattened));
            self.base.data = Value::Array(data);
        }
    }

    fn get_name(&self) -> String {
        "exception".to_owned()
    }

    fn reset(&mut self) {
        self.base.reset();
    }
}

impl ProfiledCollector for ExceptionDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    template_getters! { self, _arguments;
        "hasException" => Value::Bool(self.has_exception()),
        "getException" => self
            .get_exception()
            .map_or(Value::Null, |e| Value::new_object(e.clone())),
        "getMessage" => optional_string(self.get_message()),
        "getCode" => self.get_code().unwrap_or_default(),
        "getStatusCode" => self.get_status_code().map_or(Value::Null, Value::Int),
        "getTrace" => self.get_trace().map_or(Value::Null, |trace| {
            Value::Array(PhpArray::list(trace.into_iter().map(Value::Array)))
        }),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
