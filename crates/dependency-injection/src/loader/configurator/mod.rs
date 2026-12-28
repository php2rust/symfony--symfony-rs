//! Port of Symfony\Component\DependencyInjection\Loader\Configurator:
//! the fluent API of PHP service configuration files
//! (`$container->services()->set(...)->args([...])->tag(...)`), with
//! `AbstractConfigurator::processValue()` and the functions
//! ContainerConfigurator.php declares (`service()`, `param()`,
//! `inline_service()`, `tagged_iterator()`, ...).
//!
//! A PHP configuration file is a Rust function here, registered on a
//! [`PhpFileLoader`](super::PhpFileLoader); it gets the same
//! configurators a PHP file gets. A method takes the configurator and
//! gives it back, so chains read as in PHP:
//!
//! ```ignore
//! let services = c.services().defaults().public().services();
//! services
//!     .set(Some("foo"), Some("App\\Foo"))?
//!     .args(php_array![service("bar")])?
//!     .tag("app.tag", PhpArray::new())?;
//! ```
//!
//! PHP registers a service in `__destruct()`, when the configurator is
//! freed; here it happens when it is dropped, at the end of the
//! statement as in PHP. An error at that point (an invalid service id,
//! a prototype's bad class) cannot unwind out of `drop()`: the loader
//! keeps it and returns it once the configuration function returns,
//! where PHP throws it at the end of the statement.
//!
//! PHP's optional parameters are explicit arguments (`autowire(true)`),
//! and a configurator that takes values (`args()`, `bind()`) takes
//! [`Value`]s: [`service()`], [`inline_service()`], [`env()`], [`expr()`]
//! and [`param()`] give PHP objects that [`process_value()`] turns into
//! references and definitions as upstream does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/AbstractConfigurator.php

use std::cell::RefCell;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::argument::{AbstractArgument, Argument};
use crate::definition::Definition;
use crate::dumper::EXPRESSION;
use crate::exception::{Error, ErrorKind, Result};
use crate::object::downcast;
use crate::reference::{Parameter, Reference};

// The trait macros come first: the configurators below use them.
#[macro_use]
mod traits;

mod alias_configurator;
mod app_reference;
mod container_configurator;
mod defaults_configurator;
mod env_configurator;
mod expression_configurator;
mod from_callable_configurator;
mod inline_service_configurator;
mod instanceof_configurator;
mod parameters_configurator;
mod prototype_configurator;
mod reference_configurator;
mod service_configurator;
mod services_configurator;
mod stack_configurator;

pub use alias_configurator::AliasConfigurator;
pub use app_reference::AppReference;
/// `App`, the alias `PhpFileLoader` gives `AppReference`.
pub type App = AppReference;
pub use container_configurator::{
    ContainerConfigurator, abstract_arg, closure, env, expr, inline_service, iterator, lazy_proxy,
    param, service, service_closure, service_locator, tagged_class_map, tagged_iterator,
    tagged_iterator_with, tagged_locator, tagged_locator_with,
};
pub use defaults_configurator::DefaultsConfigurator;
pub use env_configurator::EnvConfigurator;
pub use expression_configurator::ExpressionConfigurator;
pub use from_callable_configurator::FromCallableConfigurator;
pub use inline_service_configurator::InlineServiceConfigurator;
pub use instanceof_configurator::InstanceofConfigurator;
pub use parameters_configurator::{ParamConfigurator, ParametersConfigurator};
pub use prototype_configurator::PrototypeConfigurator;
pub use reference_configurator::{
    ClosureReferenceConfigurator, LazyProxyReferenceConfigurator, ReferenceConfigurator,
};
pub use service_configurator::ServiceConfigurator;
pub use services_configurator::ServicesConfigurator;
pub use stack_configurator::StackConfigurator;
pub use traits::Lazy;

const NS: &str = "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\";

/// `AbstractConfigurator::$valuePreProcessor`.
pub type ValuePreProcessor = dyn Fn(Value, bool) -> Value + Send + Sync;

thread_local! {
    /// PHP's static property belongs to one request. Here a thread stands
    /// for it, so that kernels that boot at the same time do not remove
    /// each other's processor.
    static VALUE_PRE_PROCESSOR: RefCell<Option<Arc<ValuePreProcessor>>> =
        const { RefCell::new(None) };
}

/// `AbstractConfigurator::$valuePreProcessor = $closure` (`None`:
/// `null`), for the current thread.
pub fn set_value_pre_processor(processor: Option<Arc<ValuePreProcessor>>) {
    VALUE_PRE_PROCESSOR.set(processor);
}

fn value_pre_processor() -> Option<Arc<ValuePreProcessor>> {
    VALUE_PRE_PROCESSOR.with_borrow(Clone::clone)
}

fn invalid(message: impl Into<String>) -> Error {
    Error::invalid_argument(message)
}

/// `$value instanceof $class` for an object value.
fn is_a(value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.class() == class || o.instance_of(class))
}

/// `AbstractConfigurator::processValue($value, $allowServices)`: checks
/// that a value is valid, replacing reference and inline service
/// configurators by the reference or definition they configure.
pub fn process_value(value: Value, allow_services: bool) -> Result<Value> {
    if let Value::Array(array) = value {
        let mut out = PhpArray::new();
        for (k, v) in array.iter() {
            out.insert(k.clone(), process_value(v.clone(), allow_services)?);
        }
        let out = Value::Array(out);
        return Ok(match value_pre_processor() {
            Some(p) => p(out, allow_services),
            None => out,
        });
    }

    let value = match value_pre_processor() {
        Some(p) => p(value, allow_services),
        None => value,
    };

    if let Some(param) = downcast::<ParamConfigurator>(&value) {
        return Ok(Value::from(param.to_string()));
    }
    if let Some(env) = downcast::<EnvConfigurator>(&value) {
        return Ok(Value::from(env.to_string()));
    }

    if matches!(
        value,
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    ) || downcast::<EnumCase>(&value).is_some()
    {
        return Ok(value);
    }

    if is_a(&value, "Closure") {
        return process_closure(&value);
    }

    if !allow_services {
        return Err(invalid(format!(
            "Cannot use values of type \"{}\" in service configuration files.",
            value.debug_type()
        )));
    }

    if let Some(reference) = downcast::<ReferenceConfigurator>(&value) {
        return reference.to_reference_value();
    }

    if let Some(inline) = InlineServiceConfigurator::from_value(&value) {
        return Ok(inline
            .take_definition()
            .map_or(Value::Null, |d| d.to_value()));
    }

    if Argument::from_value(&value).is_some()
        || Definition::from_value(&value).is_some()
        || is_a(&value, EXPRESSION)
        || Parameter::from_value(&value).is_some()
        || AbstractArgument::from_value(&value).is_some()
        || Reference::from_value(&value).is_some()
    {
        return Ok(value);
    }

    Err(invalid(format!(
        "Cannot use values of type \"{}\" in service configuration files.",
        value.debug_type()
    )))
}

/// `processClosure($closure)`: a named closure as the callable it was
/// made from.
fn process_closure(value: &Value) -> Result<Value> {
    let Some(closure) = downcast::<NamedClosure>(value) else {
        return Err(anonymous_closure());
    };
    match closure {
        NamedClosure::Anonymous => Err(anonymous_closure()),
        // Convert global_function(...) closure into 'global_function'
        NamedClosure::Function(name) => Ok(Value::from(name.as_str())),
        // Convert Class::method(...) closure into ['Class', 'method']
        NamedClosure::Method {
            class,
            method,
            is_static: true,
        } => Ok(Value::Array(PhpArray::list([
            Value::from(class.as_str()),
            Value::from(method.as_str()),
        ]))),
        NamedClosure::Method { class, method, .. } => Err(invalid(format!(
            "The method \"{class}::{method}(...)\" is not static."
        ))),
    }
}

fn anonymous_closure() -> Error {
    invalid(
        "Anonymous closure not supported. The closure must be created from a static method or a global function.",
    )
}

/// A PHP `\Closure` as a configuration value: `strlen(...)`,
/// `Foo::create(...)`, `$object->method(...)` or `fn () => ...`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedClosure {
    /// `global_function(...)`.
    Function(String),
    /// `Class::method(...)` (`is_static`), or `$object->method(...)`.
    Method {
        class: String,
        method: String,
        is_static: bool,
    },
    /// An anonymous function.
    Anonymous,
}

impl NamedClosure {
    /// `$name(...)`.
    pub fn function(name: &str) -> Self {
        Self::Function(name.to_string())
    }

    /// `$class::$method(...)` of a static method.
    pub fn static_method(class: &str, method: &str) -> Self {
        Self::Method {
            class: class.to_string(),
            method: method.to_string(),
            is_static: true,
        }
    }
}

impl php2rs_compatibility_tools::value::value::PhpObject for NamedClosure {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl From<NamedClosure> for Value {
    fn from(closure: NamedClosure) -> Self {
        crate::object::object_value(closure)
    }
}

/// `\BadMethodCallException`-free stand-in for a method called on a
/// configurator whose definition `processValue()` already took
/// (`$this->definition` is `null`).
fn definition_taken(method: &str) -> Error {
    Error::new(
        ErrorKind::Other("Error".into()),
        format!("Call to a member function {method}() on null"),
    )
}
