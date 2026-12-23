//! Calling a php-value closure as one of the component's callbacks. Not an
//! upstream test.
//!
//! Upstream: none

use php_value::object::Closure;
use php_value::{Thrown, Value};
use symfony_http_client::callback;
use symfony_http_client::exception::Exception;

#[test]
fn what_a_closure_throws_is_passed_on() {
    let closure = Closure::throwing_object(|_| {
        let mut thrown = Thrown::new("DomainException", "from the closure", 5);
        thrown.previous = Some(Box::new(Thrown::new("LogicException", "before", 0)));
        Err(thrown)
    });

    let error = callback::call(&closure, &[Value::Null]).unwrap_err();

    assert_eq!("DomainException", error.class());
    assert_eq!(b"from the closure".as_slice(), error.message().as_bytes());
    assert_eq!(5, error.code());
    assert_eq!(
        Some("LogicException".to_owned()),
        error.previous().map(Exception::class)
    );
}
