//! Port of upstream's `AsJsonPathFunctionTest`.
//!
//! Upstream: symfony/json-path Tests/Attribute/AsJsonPathFunctionTest.php

use php2rs_rustfony_json_path::attribute::AsJsonPathFunction;

#[test]
fn test_attribute_stores_function_name() {
    let attribute = AsJsonPathFunction::new("upper");

    assert_eq!("upper", attribute.name);
}

#[test]
fn test_attribute_targets_classes_only() {
    // \Attribute::TARGET_CLASS
    assert_eq!(1, AsJsonPathFunction::FLAGS);
}
