//! Calling a php-value closure through the form's [`Callable`]. Not an
//! upstream test.
//!
//! Upstream: none

use php_value::object::Closure;
use php_value::{Thrown, Value};
use symfony_form::callable::Callable;
use symfony_form::exception::Error;

#[test]
fn a_closure_gives_its_value() -> Result<(), Error> {
    let callable = Callable::from_value(&Closure::object(|arguments| {
        arguments.first().cloned().unwrap_or(Value::Null)
    }))
    .unwrap();

    assert_eq!(Value::Int(3), callable.call(&[Value::Int(3)])?);
    Ok(())
}

#[test]
fn what_a_closure_throws_is_passed_on() {
    let callable = Callable::from_value(&Closure::throwing_object(|_| {
        Err(Thrown::new("DomainException", "from the closure", 5))
    }))
    .unwrap();

    let thrown = callable.call(&[]).unwrap_err().to_thrown();

    assert_eq!(
        Thrown::new("DomainException", "from the closure", 5),
        thrown
    );
}
