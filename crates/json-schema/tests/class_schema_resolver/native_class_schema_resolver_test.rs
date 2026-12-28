//! `NativeClassSchemaResolver`.
//!
//! Upstream: symfony/json-schema Tests/ClassSchemaResolver/NativeClassSchemaResolverTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_json_schema::class_schema_resolver::{
    ClassSchemaResolverInterface, NativeClassSchemaResolver,
};
use php2rs_rustfony_json_schema::{Configuration, SchemaDocument};
use rstest::rstest;

use crate::support::{assert_same, ty};

#[rstest]
#[case::rfc_3339_by_default(PhpArray::new(), "DateTimeImmutable", php_array!["type" => "string", "format" => "date-time"])]
#[case::rfc_3339_with_milliseconds(php_array!["datetime_format" => "Y-m-d\\TH:i:s.vP"], "DateTimeImmutable", php_array!["type" => "string", "format" => "date-time"])]
#[case::date(php_array!["datetime_format" => "Y-m-d"], "DateTime", php_array!["type" => "string", "format" => "date"])]
#[case::custom_date_format(php_array!["datetime_format" => "d/m/Y"], "DateTimeImmutable", php_array!["type" => "string"])]
#[case::canonical_uuid(PhpArray::new(), "Symfony\\Component\\Uid\\Uuid", php_array!["type" => "string", "format" => "uuid"])]
#[case::base58_uuid(php_array!["uid_normalization_format" => "base58"], "Symfony\\Component\\Uid\\Uuid", php_array!["type" => "string"])]
#[case::canonical_ulid(PhpArray::new(), "Symfony\\Component\\Uid\\Ulid", php_array!["type" => "string", "format" => "ulid"])]
#[case::rfc_4122_ulid(php_array!["uid_normalization_format" => "rfc4122"], "Symfony\\Component\\Uid\\Ulid", php_array!["type" => "string", "format" => "uuid"])]
fn testDefaultContextSelectsTheFormat(
    #[case] default_context: PhpArray,
    #[case] class: &str,
    #[case] expected: PhpArray,
) {
    let schema = NativeClassSchemaResolver::new(default_context)
        .resolve(
            &ty::object(class),
            &Configuration::default(),
            &SchemaDocument::new(),
            None,
        )
        .unwrap()
        .unwrap();
    assert_same(expected, schema);
}
