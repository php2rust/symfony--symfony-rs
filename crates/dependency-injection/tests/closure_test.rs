//! What PHP code sees of a `\\Closure` of the container: it can call
//! `__invoke()`, and gets the whole exception that the closure throws.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::value::PhpObject as _;
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_dependency_injection::closure::Closure;
use php2rs_rustfony_dependency_injection::service_object::{call_method, method_exists};
use php2rs_rustfony_dependency_injection::{Error, ErrorKind};

fn failing() -> Error {
    Error::new(ErrorKind::Logic, "outer")
        .with_code(7)
        .with_previous(Error::new(ErrorKind::Runtime, "inner").with_code(3))
}

#[test]
fn a_method_call_runs_the_closure() {
    let closure = Closure::object(|arguments| Ok(arguments[0].clone()));
    let result = call_method(&closure, "__INVOKE", &[Value::from("foo")]);
    assert_eq!(result.unwrap(), Value::from("foo"));
}

#[test]
fn a_closure_has_the_method_invoke() {
    let closure = Closure::object(|_| Ok(Value::Null));
    assert!(method_exists(&closure, "__invoke"));
}

#[test]
fn a_method_call_keeps_the_error() {
    let closure = Closure::object(|_| Err(failing()));
    let error = call_method(&closure, "__invoke", &[]).unwrap_err();
    let cause = error.previous().map(Error::message);
    assert_eq!(
        (error.message(), error.code(), cause),
        ("outer".to_owned(), 7, Some("inner".to_owned()))
    );
}

#[test]
fn php_code_gets_the_previous_exceptions() {
    let closure = Closure::new(|_| Err(failing()));
    let thrown = closure.call_method("__invoke", &[]).unwrap().unwrap_err();
    let previous = thrown.previous.unwrap();
    let class = ErrorKind::Runtime.class();
    assert_eq!(*previous, Thrown::new(class, "inner", 3));
}

#[test]
fn an_exception_of_php_code_keeps_its_code_and_previous() {
    let mut thrown = Thrown::new("DomainException", "outer", 7);
    thrown.previous = Some(Box::new(Thrown::new("RuntimeException", "inner", 3)));
    let error = Error::from_thrown(&thrown);
    let previous = error.previous().unwrap();
    assert_eq!(
        (
            error.class().as_str(),
            error.code(),
            previous.message(),
            previous.code()
        ),
        ("DomainException", 7, "inner".to_owned(), 3)
    );
}
