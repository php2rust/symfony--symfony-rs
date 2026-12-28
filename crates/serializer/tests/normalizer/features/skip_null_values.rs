//! SkipNullValuesTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/SkipNullValuesTestTrait.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::Component;

use super::class;
use crate::declared;
use crate::normalizer::support::normalize;

pub fn test_skip_null_values(normalizer: &Component) {
    let dummy = declared::new(&class("ObjectDummy"), &[]);
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &dummy,
        "bar",
        "present".into(),
    )
    .unwrap();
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
