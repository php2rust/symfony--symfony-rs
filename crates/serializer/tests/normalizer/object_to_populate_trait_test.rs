//! ObjectToPopulateTraitTest.php at symfony/serializer: the free function
//! `extract_object_to_populate` stands for the trait method.
//!
//! Upstream: symfony/serializer Tests/Normalizer/ObjectToPopulateTraitTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::normalizer::extract_object_to_populate;

use crate::declared;

fn proxy_dummy() -> String {
    declared::declare();
    declared::fixture("ProxyDummy")
}

#[test]
fn testExtractObjectToPopulateReturnsNullWhenKeyIsMissing() {
    let context = PhpArray::new();
    assert!(extract_object_to_populate(&proxy_dummy(), &context, None).is_none());
}

#[test]
fn testExtractObjectToPopulateReturnsNullWhenNonObjectIsProvided() {
    let context = php_array!["object_to_populate" => "not an object"];
    assert!(extract_object_to_populate(&proxy_dummy(), &context, None).is_none());
}

#[test]
fn testExtractObjectToPopulateReturnsNullWhenTheClassIsNotAnInstanceOfTheProvidedClass() {
    let context = php_array!["object_to_populate" => StdClass::object(PhpArray::new())];
    assert!(extract_object_to_populate(&proxy_dummy(), &context, None).is_none());
}

#[test]
fn testExtractObjectToPopulateReturnsObjectWhenEverythingChecksOut() {
    let class = proxy_dummy();
    let expected = declared::new(&class, &[]);
    let context = php_array!["object_to_populate" => Value::Object(expected.clone())];
    let object = extract_object_to_populate(&class, &context, None).unwrap();
    assert!(Arc::ptr_eq(&expected, &object));
}
