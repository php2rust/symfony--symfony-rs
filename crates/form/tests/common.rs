//! Helpers the tests share.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::exception::Error;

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
    () => { php2rs_compatibility_tools::value::PhpArray::new() };
    ($($k:expr => $v:expr),+ $(,)?) => {{
        let mut array = php2rs_compatibility_tools::value::PhpArray::new();
        $(array.insert(php2rs_compatibility_tools::value::Key::from($k), php2rs_compatibility_tools::value::Value::from($v));)+
        array
    }};
}

/// A PHP list literal: `list![v, ...]`.
macro_rules! list {
    ($($v:expr),* $(,)?) => {
        php2rs_compatibility_tools::value::PhpArray::list([$(php2rs_compatibility_tools::value::Value::from($v)),*])
    };
}

/// `(object) ['name' => value, ...]`.
pub fn object(properties: PhpArray) -> Value {
    php2rs_compatibility_tools::value::object::StdClass::object(properties)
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
        _ => php2rs_compatibility_tools::value::compare::loose_equals(expected, actual),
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
        .find(|(_, v)| php2rs_compatibility_tools::value::compare::loose_equals(v, needle))
        .map_or(Value::Bool(false), |(k, _)| k.to_value())
}

/// A callable that counts its calls in `calls` and returns `f`'s result.
pub fn counting(
    calls: &std::sync::Arc<std::sync::atomic::AtomicUsize>,
    f: impl Fn(&Value) -> Value + Send + Sync + 'static,
) -> php2rs_rustfony_form::Callable {
    let calls = calls.clone();
    php2rs_rustfony_form::Callable::new(move |arguments| {
        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(f(arguments.first().unwrap_or(&Value::Null)))
    })
}

/// `new \DateTimeImmutable($text)`.
pub fn date_immutable(text: &str) -> Value {
    let zone = php2rs_compatibility_tools::date::date_default_timezone_get();
    match php2rs_compatibility_tools::date::DateTimeImmutable::new(text, Some(&zone)) {
        Ok(date) => Value::new_object(date),
        Err(error) => panic!("{text}: {error:?}"),
    }
}

/// The messages of the errors of the form itself.
pub fn error_messages(form: &php2rs_rustfony_form::FormRef) -> Result<Vec<String>, Error> {
    Ok(form
        .get_errors(false, true)?
        .iter()
        .filter_map(|item| item.error())
        .map(|error| error.get_message().to_owned())
        .collect())
}

/// The first array with the entries of the second one whose keys it does
/// not have (`$array + $defaults`).
pub fn with_defaults(mut array: PhpArray, defaults: &PhpArray) -> PhpArray {
    for (key, value) in defaults.iter() {
        if !array.contains_key(key) {
            array.insert(key.clone(), value.clone());
        }
    }
    array
}

/// The form did not accept a submitted array: `assertFalse(
/// $form->isSynchronized())` and the message of the transformation
/// failure.
#[track_caller]
pub fn assert_array_is_rejected(form: &php2rs_rustfony_form::FormRef) {
    assert!(!form.is_synchronized());
    assert_eq!(
        Some("Submitted data was expected to be text or number, array given.".to_owned()),
        form.get_transformation_failure()
            .map(|failure| failure.message)
    );
}
