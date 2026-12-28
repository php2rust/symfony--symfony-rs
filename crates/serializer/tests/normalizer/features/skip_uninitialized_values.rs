//! SkipUninitializedValuesTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/SkipUninitializedValuesTestTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::Component;

use super::class;
use crate::declared;
use crate::normalizer::support::{denormalize, normalize};

/// `skipUninitializedValuesFlagProvider()`.
pub fn skip_uninitialized_values_flag_provider() -> Vec<PhpArray> {
    vec![
        // 'passed manually'
        php_array!["skip_uninitialized_values" => true, "groups" => php_array!["foo"]],
        // 'using default context value'
        php_array!["groups" => php_array!["foo"]],
    ]
}

pub fn test_skip_uninitialized_values(normalizer: &Component, context: &PhpArray) {
    let with_getters = class("TypedPropertiesObjectWithGetters");
    let object = declared::value(&with_getters, &[]);
    let result = normalize(normalizer, &object, None, context).unwrap();
    assert_eq!(Value::Array(php_array!["initialized" => "value"]), result);

    let object_to_populate = declared::new(&with_getters, &[]);
    // `[...] + $context`: the left keys win.
    let mut full = php_array![
        "object_to_populate" => Value::Object(object_to_populate.clone()),
        "deep_object_to_populate" => true,
    ];
    for (k, v) in context.iter() {
        if !full.contains_key(k) {
            full.insert(k.clone(), v.clone());
        }
    }
    denormalize(
        normalizer,
        php_array!["unInitialized" => "value"],
        &with_getters,
        None,
        &full,
    )
    .unwrap();
    assert_eq!(
        Value::from("value"),
        declared::call(&object_to_populate, "getUninitialized", &[])
    );
}

pub fn test_without_skip_uninitialized_values(normalizer: &Component) {
    let object = declared::value(&class("TypedPropertiesObjectWithGetters"), &[]);
    let error = normalize(
        normalizer,
        &object,
        None,
        &php_array!["skip_uninitialized_values" => false, "groups" => php_array!["foo"]],
    )
    .expect_err("Normalizing an object with uninitialized property should have failed");
    assert!(
        error.is_a("Symfony\\Component\\PropertyAccess\\Exception\\UninitializedPropertyException"),
        "{error:?}"
    );
    assert!(error.get_message().contains("unInitialized"));
}
