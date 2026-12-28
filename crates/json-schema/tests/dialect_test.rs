//! `Dialect`.
//!
//! Upstream: symfony/json-schema Tests/DialectTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_json_schema::{Dialect, NullSyntax};

use crate::support::assert_same;

#[test]
fn testJsonSchema202012Keywords() {
    let dialect = Dialect::json_schema_202012();
    assert_same(
        php_array!["const" => "draft"],
        dialect.const_("draft".into()),
    );
    assert_same(
        php_array!["exclusiveMinimum" => 0],
        dialect.exclusive_minimum(0.into()),
    );
    assert_same(
        php_array!["exclusiveMaximum" => 1.5],
        dialect.exclusive_maximum(1.5.into()),
    );
    assert_same(
        php_array!["examples" => php_array!["jane@example.com"]],
        dialect.example("jane@example.com".into()),
    );
}

#[test]
fn testOpenApi30Keywords() {
    let dialect = Dialect::open_api_30();
    assert_same(
        php_array!["enum" => php_array!["draft"]],
        dialect.const_("draft".into()),
    );
    assert_same(
        php_array!["minimum" => 0, "exclusiveMinimum" => true],
        dialect.exclusive_minimum(0.into()),
    );
    assert_same(
        php_array!["maximum" => 1.5, "exclusiveMaximum" => true],
        dialect.exclusive_maximum(1.5.into()),
    );
    assert_same(
        php_array!["example" => "jane@example.com"],
        dialect.example("jane@example.com".into()),
    );
}

#[test]
fn testReferenceSiblingsSupport() {
    assert!(Dialect::json_schema_202012().supports_ref_siblings);
    assert!(Dialect::open_api_31().supports_ref_siblings);
    assert!(!Dialect::open_api_30().supports_ref_siblings);
}

#[test]
fn testNumericExclusiveBoundsFlagDrivesBothBounds() {
    let dialect = Dialect {
        supports_numeric_exclusive_bounds: false,
        ..Dialect::new("#/$defs/", NullSyntax::Union)
    };
    assert_same(
        php_array!["minimum" => 1, "exclusiveMinimum" => true],
        dialect.exclusive_minimum(1.into()),
    );
    assert_same(
        php_array!["maximum" => 9, "exclusiveMaximum" => true],
        dialect.exclusive_maximum(9.into()),
    );
}
