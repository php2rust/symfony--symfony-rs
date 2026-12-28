//! `LazyString::fromCallable()` as the factory of a service.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_string::lazy_string::{self, Callable, LazyString, Returned};

use crate::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use crate::closure::Closure;
use crate::exception::{Error, Result};

/// `LazyString::fromCallable($callback, ...$arguments)` for a callback
/// the container gives: a closure.
fn lazy_string_from_callable(arguments: &PhpArray) -> Result<Value> {
    let mut values = arguments.values().cloned();
    let callback = values.next().unwrap_or_default();
    let rest: Vec<Value> = values.collect();
    let Some(closure) = Closure::from_value(&callback).cloned() else {
        return Err(Error::logic(format!(
            "LazyString::fromCallable() of {} needs PHP code to run, which this port does not do; only a closure is supported.",
            callback.debug_type()
        )));
    };
    let callable = Callable::new("Closure::__invoke", move |arguments: &[Value]| {
        closure
            .invoke(arguments)
            .map(Returned::Value)
            .map_err(lazy_string::Thrown::callback)
    });
    Ok(Value::new_object(LazyString::from_callable(callable, rest)))
}

/// Declares `LazyString` and its static method `fromCallable()` to
/// `registry`, keeping what the registry knows of the class.
pub fn register_classes(registry: &mut ClassRegistry) {
    let mut lazy = registry.class(lazy_string::CLASS).map_or_else(
        || ClassMetadata::class(lazy_string::CLASS),
        |c| (*c).clone(),
    );
    match lazy
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case("fromCallable"))
    {
        Some(method) => {
            method.implementation = MethodMetadata::default()
                .with_implementation(lazy_string_from_callable)
                .implementation;
        }
        None => lazy.methods.push(
            MethodMetadata::public("fromCallable")
                .with_static(true)
                .with_return_type("static")
                .with_implementation(lazy_string_from_callable),
        ),
    }
    registry.add_class(lazy);
}
