//! ConstructorArgumentsTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/ConstructorArgumentsTestTrait.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::Component;
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::normalizer::abstract_normalizer::ErrorCollector;

use super::class;
use crate::declared::{self, assert_equals};
use crate::normalizer::support::{ctx, denormalize, expect_error};

pub fn test_default_constructor_arguments(denormalizer: &Component) {
    let object = class("ConstructorArgumentsObject");
    let result = denormalize(
        denormalizer,
        php_array!["foo" => 10],
        &object,
        Some("json"),
        &php_array![
            "default_constructor_arguments" => php_array![
                object.as_str() => php_array!["foo" => "", "bar" => "", "baz" => Value::Null],
            ],
        ],
    )
    .unwrap();
    assert_equals(
        declared::value(&object, &[10.into(), "".into(), Value::Null]),
        &result,
    );
}

pub fn test_metadata_aware_name_convertor_with_not_serialized_constructor_parameter(
    denormalizer: &Component,
) {
    let dummy = declared::fixture("NotSerializedConstructorArgumentDummy");
    let obj = declared::new(&dummy, &["buz".into()]);
    declared::call(&obj, "setBar", &["xyz".into()]);
    assert_equals(
        Value::Object(obj),
        &denormalize(
            denormalizer,
            php_array!["bar" => "xyz"],
            &dummy,
            None,
            &php_array![
                "default_constructor_arguments" => php_array![dummy.as_str() => php_array!["foo" => "buz"]],
            ],
        )
        .unwrap(),
    );
}

pub fn test_constructor_with_missing_data(normalizer: &Component) {
    let object = class("ConstructorArgumentsObject");
    let error = expect_error(
        denormalize(normalizer, php_array!["bar" => 10], &object, None, &ctx()),
        "MissingConstructorArgumentsException",
        None,
    );
    let Class::MissingConstructorArguments {
        missing_arguments,
        class,
    } = &error.class
    else {
        unreachable!()
    };
    assert_eq!(Some(object.as_str()), class.as_deref());
    assert_eq!(
        format!(
            "Cannot create an instance of \"{object}\" from serialized data because its constructor requires the following parameters to be present : \"$foo\", \"$baz\"."
        ),
        error.get_message()
    );
    assert_eq!(
        &["foo".to_owned(), "baz".to_owned()][..],
        missing_arguments.as_slice()
    );
}

pub fn test_exceptions_are_collected_for_constructor_with_missing_data(normalizer: &Component) {
    let (exceptions, value) = ErrorCollector::value();
    denormalize(
        normalizer,
        php_array!["bar" => 10],
        &class("ConstructorArgumentsObject"),
        None,
        &php_array!["not_normalizable_value_exceptions" => value],
    )
    .unwrap();
    let exceptions = exceptions.errors();
    assert_eq!(2, exceptions.len());
    assert_eq!(
        "Failed to create object because the class misses the \"foo\" property.",
        exceptions[0].get_message()
    );
    assert_eq!(
        "Failed to create object because the class misses the \"baz\" property.",
        exceptions[1].get_message()
    );
}
