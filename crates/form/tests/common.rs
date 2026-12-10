//! Helpers the tests share.
//!
//! Upstream: none

use php_value::{Key, PhpArray, Value};
use symfony_form::exception::Error;

/// The namespace of this component's exception classes.
pub const EXCEPTION: &str = "Symfony\\Component\\Form\\Exception\\";

/// `$this->expectException($class)`: `result` is an error of the class
/// (a short name is in the component's exception namespace).
pub fn assert_exception<T: std::fmt::Debug>(class: &str, result: Result<T, Error>) {
    let class = if class.contains('\\') {
        class.to_owned()
    } else {
        format!("{EXCEPTION}{class}")
    };
    match result {
        Err(error) => assert!(
            error.is_a(&class),
            "{} is not a {class}",
            error.class_name()
        ),
        Ok(value) => panic!("expected {class}, got {value:?}"),
    }
}

/// An array literal with string keys.
pub fn array<const N: usize>(elements: [(&str, Value); N]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in elements {
        array.insert(Key::from_bytes(key.as_bytes()), value);
    }
    Value::from(array)
}
