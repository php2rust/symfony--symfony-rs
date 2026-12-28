//! FilterBoolTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/FilterBoolTestTrait.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::Component;

use super::class;
use crate::declared;
use crate::normalizer::support::denormalize;

pub fn test_object_with_bool_arguments(
    normalizer: &Component,
    expected_value: Option<bool>,
    parameter_value: Option<&str>,
) {
    let dummy = denormalize(
        normalizer,
        php_array!["value" => parameter_value.map_or(Value::Null, Value::from)],
        &class("FilterBoolObject"),
        None,
        &php_array!["filter_bool" => true],
    )
    .unwrap();
    assert_eq!(
        expected_value.map_or(Value::Null, Value::Bool),
        declared::get(dummy.as_object().unwrap(), "value")
    );
}
