//! SkipNullValuesTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/SkipNullValuesTestTrait.php

use php_value::{Value, php_array};
use symfony_serializer::Component;

use super::class;
use crate::declared;
use crate::normalizer::support::normalize;

pub fn test_skip_null_values(normalizer: &Component) {
    let dummy = declared::new(&class("ObjectDummy"), &[]);
    php_value::reflection::engine::write_property(&dummy, "bar", "present".into()).unwrap();
    let result = normalize(
        normalizer,
        &Value::Object(dummy),
        None,
        &php_array!["skip_null_values" => true],
    )
    .unwrap();
    assert_eq!(
        Value::Array(php_array!["fooBar" => "present", "bar" => "present"]),
        result
    );
}
