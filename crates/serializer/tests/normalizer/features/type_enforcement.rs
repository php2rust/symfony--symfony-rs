//! TypeEnforcementTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/TypeEnforcementTestTrait.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::Component;

use super::class;
use crate::declared;
use crate::normalizer::support::{ctx, denormalize, expect_error};

pub fn test_reject_invalid_type(denormalizer: &Component) {
    let outer = class("ObjectOuter");
    expect_error(
        denormalize(
            denormalizer,
            php_array!["date" => "foo"],
            &outer,
            None,
            &ctx(),
        ),
        "UnexpectedValueException",
        Some(&format!(
            "The type of the \"date\" attribute for class \"{outer}\" must be one of \"DateTimeInterface\" (\"string\" given)."
        )),
    );
}

pub fn test_reject_invalid_key(denormalizer: &Component) {
    expect_error(
        denormalize(
            denormalizer,
            php_array!["inners" => php_array!["a" => php_array!["foo" => 1]]],
            &class("ObjectOuter"),
            None,
            &ctx(),
        ),
        "UnexpectedValueException",
        Some("The type of the key \"a\" must be \"int\" (\"string\" given)."),
    );
}

pub fn test_do_not_reject_invalid_type_on_disable_type_enforcement_context_option(
    denormalizer: &Component,
) {
    let result = denormalize(
        denormalizer,
        php_array!["number" => "foo"],
        &class("TypeEnforcementNumberObject"),
        None,
        &php_array!["disable_type_enforcement" => true],
    )
    .unwrap();
    assert_eq!(
        Value::from("foo"),
        declared::get(result.as_object().unwrap(), "number")
    );
}
