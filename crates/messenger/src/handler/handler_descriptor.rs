//! Port of Symfony\Component\Messenger\Handler\HandlerDescriptor.php: a
//! handler and its options.
//!
//! PHP finds the name by reflecting on the callable; here the caller
//! gives it: `"Closure"` for an anonymous function, `"Class::method"` for
//! a method, the function name for a named function.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Handler/HandlerDescriptor.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::batch_handler::BatchHandlerInterface;
use crate::exception::Result;

/// The handler's closure: `$handler(...$arguments)`. The arguments are
/// the message, then the acknowledger of a batch handler, then the
/// `HandlerArgumentsStamp` arguments.
pub type HandlerFn = Arc<dyn Fn(&[Value]) -> Result<Value> + Send + Sync>;

/// A parameter of a handler typed with `Envelope` or with a stamp class
/// (an entry of `getStampParameters()`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "what PHP's reflection tells about a parameter"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StampParameter {
    pub name: String,
    pub class: String,
    pub allows_null: bool,
    pub has_default: bool,
    /// The position among the handler's parameters; the message is 0.
    pub position: usize,
}

/// `HandlerDescriptor`.
#[derive(Clone)]
pub struct HandlerDescriptor {
    handler: HandlerFn,
    name: String,
    batch_handler: Option<Arc<dyn BatchHandlerInterface>>,
    options: PhpArray,
    stamp_parameters: Vec<StampParameter>,
}

impl fmt::Debug for HandlerDescriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandlerDescriptor")
            .field("name", &self.name)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl HandlerDescriptor {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Handler\\HandlerDescriptor";

    /// `new HandlerDescriptor($handler, $options)` for a callable PHP
    /// reflects as `name`.
    pub fn new(name: impl Into<String>, handler: HandlerFn, options: PhpArray) -> Self {
        Self {
            handler,
            name: name.into(),
            batch_handler: None,
            options,
            stamp_parameters: Vec::new(),
        }
    }

    /// The same for an anonymous function: its name is `Closure`.
    pub fn closure(
        handler: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static,
        options: PhpArray,
    ) -> Self {
        Self::new("Closure", Arc::new(handler), options)
    }

    /// The same for an invokable object that implements
    /// `BatchHandlerInterface`: its name is `Class::__invoke`.
    pub fn batch(
        batch_handler: Arc<dyn BatchHandlerInterface>,
        handler: HandlerFn,
        options: PhpArray,
    ) -> Self {
        Self {
            handler,
            name: format!("{}::__invoke", batch_handler.debug_type()),
            batch_handler: Some(batch_handler),
            options,
            stamp_parameters: Vec::new(),
        }
    }

    /// The parameters that PHP finds by reflection: those after the first
    /// one that are typed with `Envelope` or with a stamp class, and are
    /// not variadic.
    #[must_use]
    pub fn with_stamp_parameters(
        mut self,
        parameters: impl IntoIterator<Item = StampParameter>,
    ) -> Self {
        self.stamp_parameters = parameters.into_iter().collect();
        self
    }

    /// `getStampParameters()`.
    pub fn get_stamp_parameters(&self) -> &[StampParameter] {
        &self.stamp_parameters
    }

    /// `getHandler()`.
    pub fn get_handler(&self) -> &HandlerFn {
        &self.handler
    }

    /// `getName()`: the name, then `@alias` when the `alias` option is set.
    pub fn get_name(&self) -> String {
        match self.get_option("alias") {
            Value::Null => self.name.clone(),
            alias => {
                let alias =
                    php2rs_compatibility_tools::value::ops::to_string(&alias).unwrap_or_default();
                format!(
                    "{}@{}",
                    self.name,
                    String::from_utf8_lossy(alias.as_bytes())
                )
            }
        }
    }

    /// `getBatchHandler()`.
    pub fn get_batch_handler(&self) -> Option<&Arc<dyn BatchHandlerInterface>> {
        self.batch_handler.as_ref()
    }

    /// `getOption($option)`: `null` when it is not set.
    pub fn get_option(&self, option: &str) -> Value {
        self.options
            .get(&Key::from_bytes(option.as_bytes()))
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `getOptions()`.
    pub const fn get_options(&self) -> &PhpArray {
        &self.options
    }
}
