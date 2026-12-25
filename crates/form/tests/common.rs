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
    let class = if let Some(global) = class.strip_prefix('\\') {
        global.to_owned()
    } else if class.contains('\\') {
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

/// A PHP array literal: `arr![k => v, ...]`.
macro_rules! arr {
    () => { php_value::PhpArray::new() };
    ($($k:expr => $v:expr),+ $(,)?) => {{
        let mut array = php_value::PhpArray::new();
        $(array.insert(php_value::Key::from($k), php_value::Value::from($v));)+
        array
    }};
}

/// A PHP list literal: `list![v, ...]`.
macro_rules! list {
    ($($v:expr),* $(,)?) => {
        php_value::PhpArray::list([$(php_value::Value::from($v)),*])
    };
}

/// `(object) ['name' => value, ...]`.
pub fn object(properties: PhpArray) -> Value {
    php_value::object::StdClass::object(properties)
}

/// `$object->$name`.
pub fn property(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|o| o.property(name.as_bytes()))
        .unwrap_or(Value::Null)
}

/// `assertSame()` on arrays.
#[track_caller]
pub fn assert_same(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::from(expected.clone()).identical(&Value::from(actual.clone())),
        "expected {expected:?}, got {actual:?}"
    );
}

/// PHPUnit's `assertEquals()`: arrays by key (in any order), objects of
/// the same class by their properties, other values with `==`.
pub fn equals(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|w| equals(v, w)))
        }
        (Value::Object(a), Value::Object(b)) => {
            expected.identical(actual)
                || (a.class() == b.class()
                    && equals(&Value::from(a.properties()), &Value::from(b.properties())))
        }
        (Value::Array(_) | Value::Object(_), _) | (_, Value::Array(_) | Value::Object(_)) => false,
        _ => php_value::compare::loose_equals(expected, actual),
    }
}

/// `assertEquals()`.
#[track_caller]
pub fn assert_equals(expected: &Value, actual: &Value) {
    assert!(
        equals(expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `array_search($needle, $haystack)` (loose): the key, or `false`.
pub fn array_search(needle: &Value, haystack: &PhpArray) -> Value {
    haystack
        .iter()
        .find(|(_, v)| php_value::compare::loose_equals(v, needle))
        .map_or(Value::Bool(false), |(k, _)| k.to_value())
}

/// A callable that counts its calls in `calls` and returns `f`'s result.
pub fn counting(
    calls: &std::sync::Arc<std::sync::atomic::AtomicUsize>,
    f: impl Fn(&Value) -> Value + Send + Sync + 'static,
) -> symfony_form::Callable {
    let calls = calls.clone();
    symfony_form::Callable::new(move |arguments| {
        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(f(arguments.first().unwrap_or(&Value::Null)))
    })
}
