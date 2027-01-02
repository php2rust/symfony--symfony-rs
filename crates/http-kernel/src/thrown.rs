//! What PHP-style code threw, a [`Thrown`], as the kernel asks a throwable:
//! `instanceof`, `getPrevious()`, and the status code and the headers of an
//! `HttpExceptionInterface`. An exception object answers itself; for a
//! [`Thrown`] without one, the kernel knows its own classes, those of
//! `HttpFoundation` and those of PHP.
//!
//! Upstream: none

use std::error::Error;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::is_instance;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, ops};

use crate::exception::{
    HTTP_EXCEPTION_INTERFACE, HttpClass, HttpException, PhpClass, Throwable, instance_of,
};
use crate::throwable_object::throwable_of;

/// `$thrown instanceof $class`.
pub(crate) fn is_a(thrown: &Thrown, class: &str) -> bool {
    if thrown.class.eq_ignore_ascii_case(class) {
        return true;
    }
    if let Some(object) = &thrown.object {
        return is_instance(&**object, class);
    }
    ancestry(&thrown.class).contains(&class)
}

/// The classes that the class `name` is an instance of: a class that the
/// kernel does not know extends `\Error` if its name says so, else
/// `\Exception`.
fn ancestry(name: &str) -> Vec<&'static str> {
    if let Some(class) = HttpClass::named(name) {
        return class.ancestry();
    }
    if let Some(class) = symfony_http_foundation::exception::Class::named(name) {
        return class.ancestry().to_vec();
    }
    let known = PhpClass::ALL
        .iter()
        .find(|class| class.ancestry().first() == Some(&name));
    let class = match known {
        Some(class) => *class,
        None if name.ends_with("Error") => PhpClass::Error,
        None => PhpClass::Exception,
    };
    class.ancestry().to_vec()
}

/// `$thrown->getPrevious()`.
pub(crate) fn previous(thrown: &Thrown) -> Option<Throwable> {
    let given = thrown
        .object
        .as_ref()
        .and_then(|object| object.call_method("getPrevious", &[])?.ok());
    given.as_ref().and_then(throwable_of).or_else(|| {
        let previous = thrown.previous.as_deref()?;
        Some(Arc::new(previous.clone()) as Throwable)
    })
}

/// `getStatusCode()` and `getHeaders()` of `$e`, when it is an
/// `HttpExceptionInterface`: an [`HttpException`], or an exception of
/// PHP-style code that extends one or implements the interface.
pub fn http_status(e: &(dyn Error + 'static)) -> Option<(i64, PhpArray)> {
    if let Some(e) = e.downcast_ref::<HttpException>() {
        return Some((e.get_status_code(), e.get_headers().clone()));
    }
    let thrown = e.downcast_ref::<Thrown>()?;
    if !instance_of(e, HTTP_EXCEPTION_INTERFACE) {
        return None;
    }
    let Some(object) = &thrown.object else {
        let status = HttpClass::named(&thrown.class)?.status_code()?;
        return Some((status, PhpArray::new()));
    };
    let status = object.call_method("getStatusCode", &[])?.ok()?;
    let headers = match object.call_method("getHeaders", &[]) {
        Some(Ok(Value::Array(headers))) => headers,
        _ => PhpArray::new(),
    };
    Some((ops::to_int(&status), headers))
}
