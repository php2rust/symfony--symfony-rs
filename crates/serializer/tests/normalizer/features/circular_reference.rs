//! CircularReferenceTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/CircularReferenceTestTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::Component;
use php2rs_rustfony_serializer::php::Callback;

use crate::normalizer::support::{expect_error, normalize};

/// `provideUnableToNormalizeCircularReference()`: default context,
/// context, expected limit.
pub fn provide_unable_to_normalize_circular_reference() -> Vec<(PhpArray, PhpArray, i64)> {
    vec![
        (PhpArray::new(), PhpArray::new(), 1),
        (
            php_array!["circular_reference_limit" => 2],
            PhpArray::new(),
            2,
        ),
        (
            php_array!["circular_reference_limit" => 2],
            php_array!["circular_reference_limit" => 3],
            3,
        ),
    ]
}

pub fn test_unable_to_normalize_circular_reference(
    normalizer: &Component,
    obj: &Value,
    context: &PhpArray,
    expected_limit: i64,
) {
    let class = obj.as_object().unwrap().class().to_owned();
    expect_error(
        normalize(normalizer, obj, None, context),
        "CircularReferenceException",
        Some(&format!(
            "A circular reference has been detected when serializing the object of class \"{class}\" (configured limit: {expected_limit})."
        )),
    );
}

pub fn test_circular_reference_handler(normalizer: &Component, obj: &Value) {
    let class = obj.as_object().unwrap().class().to_owned();
    let expected = php_array!["me" => class.as_str()];
    let handler_class = class;
    let context = php_array![
        "circular_reference_handler" => Callback::object(move |args| {
            let actual = args[0].as_object().expect("an object");
            assert_eq!(handler_class, actual.class());
            assert_eq!(Value::from("test"), args[1]);
            assert!(args[2].as_array().unwrap().contains_key(&"foo".into()));
            Ok(Value::from(actual.class()))
        }),
        "foo" => "bar",
    ];
    crate::declared::assert_equals(
        expected,
        &normalize(normalizer, obj, Some("test"), &context).unwrap(),
    );
}
