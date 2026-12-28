//! `DialectKeywords`.
//!
//! Upstream: symfony/json-schema Tests/DialectKeywordsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_json_schema::DialectKeywords;
use rstest::rstest;

use crate::support::{assert_same, at};

#[rstest]
#[case::unconstrained(PhpArray::new(), php_array!["a", "b", Value::Null])]
#[case::annotations_only(php_array!["title" => "Code", "default" => "a", "description" => "An arbitrary value.", "readOnly" => true], php_array!["a", "b", Value::Null])]
#[case::keywords_for_other_types(php_array!["format" => "uuid", "minLength" => 1, "x-kind" => "code"], php_array!["a", "b", Value::Null])]
#[case::reference(php_array!["$ref" => "#/$defs/Code"], php_array!["a", "b"])]
#[case::not_nullable(php_array!["type" => "string"], php_array!["a", "b"])]
#[case::type_union(php_array!["type" => php_array!["string", "null"]], php_array!["a", "b", Value::Null])]
#[case::nullable_flag(php_array!["type" => "string", "nullable" => true], php_array!["a", "b", Value::Null])]
#[case::anyof_branch(php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/Code"], php_array!["type" => "null"]]], php_array!["a", "b", Value::Null])]
#[case::true_anyof_branch(php_array!["anyOf" => php_array![php_array!["type" => "string"], true]], php_array!["a", "b", Value::Null])]
#[case::false_anyof_branch(php_array!["anyOf" => php_array![php_array!["type" => "string"], false]], php_array!["a", "b"])]
#[case::unconstrained_anyof_branch(php_array!["anyOf" => php_array![php_array!["type" => "string"], PhpArray::new()]], php_array!["a", "b", Value::Null])]
fn testEnumKeepsNullWhenTheSchemaAllowsIt(
    #[case] schema: PhpArray,
    #[case] expected_enum: PhpArray,
) {
    assert_same(
        expected_enum,
        at(
            DialectKeywords::enum_(&schema, vec!["a".into(), "b".into()]),
            &["enum"],
        ),
    );
}

#[rstest]
#[case::unconstrained(PhpArray::new(), php_array!["not" => php_array!["enum" => php_array![Value::Null]]])]
#[case::annotations_only(php_array!["title" => "Code", "description" => "An arbitrary value.", "default" => "a", "deprecated" => false, "readOnly" => true, "writeOnly" => false, "example" => "a", "examples" => php_array!["a"], "$comment" => "Generated"], php_array!["title" => "Code", "description" => "An arbitrary value.", "default" => "a", "deprecated" => false, "readOnly" => true, "writeOnly" => false, "example" => "a", "examples" => php_array!["a"], "$comment" => "Generated", "not" => php_array!["enum" => php_array![Value::Null]]])]
#[case::keywords_for_other_types(php_array!["format" => "uuid", "minLength" => 1, "x-kind" => "code"], php_array!["format" => "uuid", "minLength" => 1, "x-kind" => "code", "not" => php_array!["enum" => php_array![Value::Null]]])]
#[case::reference(php_array!["$ref" => "#/$defs/Code"], php_array!["$ref" => "#/$defs/Code"])]
#[case::not_nullable(php_array!["type" => "string"], php_array!["type" => "string"])]
#[case::type_union(php_array!["type" => php_array!["string", "null"]], php_array!["type" => "string"])]
#[case::nullable_flag(php_array!["type" => "string", "nullable" => true], php_array!["type" => "string"])]
#[case::anyof_branch(php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/Code"], php_array!["type" => "null"]]], php_array!["anyOf" => php_array![php_array!["$ref" => "#/$defs/Code"]]])]
#[case::true_anyof_branch(php_array!["anyOf" => php_array![php_array!["type" => "string"], true]], php_array!["anyOf" => php_array![php_array!["type" => "string"], php_array!["not" => php_array!["enum" => php_array![Value::Null]]]]])]
#[case::false_anyof_branch(php_array!["anyOf" => php_array![php_array!["type" => "string"], false]], php_array!["anyOf" => php_array![php_array!["type" => "string"]]])]
#[case::unconstrained_anyof_branch(php_array!["anyOf" => php_array![php_array!["type" => "string"], PhpArray::new()]], php_array!["anyOf" => php_array![php_array!["type" => "string"], php_array!["not" => php_array!["enum" => php_array![Value::Null]]]]])]
#[case::enum_(php_array!["enum" => php_array!["a", Value::Null]], php_array!["enum" => php_array!["a"]])]
#[case::null_const(php_array!["const" => Value::Null], php_array!["enum" => PhpArray::new()])]
#[case::only_null(php_array!["type" => "null"], php_array!["enum" => PhpArray::new()])]
fn testWithoutNullRestrictsTheSchema(#[case] schema: PhpArray, #[case] expected: PhpArray) {
    assert_same(expected, DialectKeywords::without_null(&schema));
}
