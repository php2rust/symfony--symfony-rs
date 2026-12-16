//! Port of Symfony\Component\DependencyInjection\Argument\LazyClosure.php:
//! the run-time half, a holder whose `service` property is created on
//! first read.
//!
//! `getCode()` is [`ContainerBuilder::lazy_closure`](crate::ContainerBuilder::lazy_closure).
//! A string the initializer gives is a class name: the service is
//! `newInstanceWithoutConstructor()` of that class in the
//! [`current_class_registry()`], or of the class alone outside a
//! creation.
//!
//! Upstream: symfony/dependency-injection Argument/LazyClosure.php

use std::sync::Mutex;

use php_value::value::PhpObject;
use php_value::{PhpArray, Value};

use crate::class_metadata::{ClassMetadata, current_class_registry};
use crate::exception::{Error, Result};
use crate::object::{downcast, object_value};
use crate::service_creator::new_instance_without_constructor;

/// The `$initializer` closure.
type Initializer = Box<dyn Fn() -> Result<Value> + Send>;

enum State {
    /// `$initializer` is set.
    Pending(Initializer),
    /// `$service` is set.
    Ready(Value),
}

/// `LazyClosure`.
pub struct LazyClosure {
    state: Mutex<State>,
}

impl std::fmt::Debug for LazyClosure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyClosure").finish_non_exhaustive()
    }
}

impl LazyClosure {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Argument\\LazyClosure";

    /// `new LazyClosure($initializer)`.
    pub fn new(initializer: impl Fn() -> Result<Value> + Send + 'static) -> Self {
        Self {
            state: Mutex::new(State::Pending(Box::new(initializer))),
        }
    }

    /// `$closure->$name` (`__get()`): only `service` can be read.
    pub fn get(&self, name: &str) -> Result<Value> {
        if name != "service" {
            return Err(Error::invalid_argument(format!(
                "Cannot read property \"{name}\" from a lazy closure."
            )));
        }
        self.service()
    }

    /// `$closure->service`: the service, created on the first read. An
    /// initializer that throws stays, for the next read.
    pub fn service(&self) -> Result<Value> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let service = match &*state {
            State::Ready(service) => return Ok(service.clone()),
            State::Pending(initializer) => match initializer()? {
                Value::String(class) => {
                    let class = class.to_string_lossy().into_owned();
                    let reflected = current_class_registry()
                        .and_then(|registry| registry.class(&class))
                        .map_or_else(|| ClassMetadata::class(&class), |c| (*c).clone());
                    new_instance_without_constructor(&reflected)
                }
                service => service,
            },
        };
        *state = State::Ready(service.clone());
        Ok(service)
    }

    pub fn from_value(value: &Value) -> Option<&Self> {
        downcast::<Self>(value)
    }
}

impl PhpObject for LazyClosure {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The `service` property once it is set; the private `$initializer`
    /// closure is not listed.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        if let State::Ready(service) = &*self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            properties.insert("service", service.clone());
        }
        properties
    }
}

impl From<LazyClosure> for Value {
    fn from(closure: LazyClosure) -> Self {
        object_value(closure)
    }
}
