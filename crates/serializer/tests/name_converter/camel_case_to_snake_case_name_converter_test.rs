//! CamelCaseToSnakeCaseNameConverterTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/NameConverter/CamelCaseToSnakeCaseNameConverterTest.php

use php_value::{PhpArray, Value};
use symfony_serializer::exception::Class;
use symfony_serializer::name_converter::{
    CamelCaseToSnakeCaseNameConverter, NameConverterInterface, REQUIRE_SNAKE_CASE_PROPERTIES,
};

/// `attributeProvider()`: underscored, camel-cased, lower camel case.
pub const ATTRIBUTE_PROVIDER: [(&str, &str, bool); 6] = [
    ("coop_tilleuls", "coopTilleuls", true),
    ("_kevin_dunglas", "_kevinDunglas", true),
    ("this_is_a_test", "thisIsATest", true),
    ("coop_tilleuls", "CoopTilleuls", false),
    ("_kevin_dunglas", "_kevinDunglas", false),
    ("this_is_a_test", "ThisIsATest", false),
];

#[test]
fn testInterface() {
    let attribute_metadata = CamelCaseToSnakeCaseNameConverter::new(None, true);
    let _: &dyn NameConverterInterface = &attribute_metadata;
}

#[test]
fn testNormalize() {
    for (underscored, camel_cased, use_lower_camel_case) in ATTRIBUTE_PROVIDER {
        let name_converter = CamelCaseToSnakeCaseNameConverter::new(None, use_lower_camel_case);
        assert_eq!(
            name_converter
                .normalize(camel_cased, None, None, &PhpArray::new())
                .unwrap(),
            underscored
        );
    }
}

#[test]
fn testDenormalize() {
    for (underscored, camel_cased, use_lower_camel_case) in ATTRIBUTE_PROVIDER {
        let name_converter = CamelCaseToSnakeCaseNameConverter::new(None, use_lower_camel_case);
        assert_eq!(
            name_converter
                .denormalize(underscored, None, None, &PhpArray::new())
                .unwrap(),
            camel_cased
        );
    }
}

fn require_snake_case() -> PhpArray {
    let mut context = PhpArray::new();
    context.insert(REQUIRE_SNAKE_CASE_PROPERTIES, Value::Bool(true));
    context
}

#[test]
fn testDenormalizeWithContext() {
    let name_converter = CamelCaseToSnakeCaseNameConverter::new(None, true);
    let denormalized_value = name_converter
        .denormalize("last_name", None, None, &require_snake_case())
        .unwrap();
    assert_eq!(denormalized_value, "lastName");
}

#[test]
fn testErrorDenormalizeWithContext() {
    let name_converter = CamelCaseToSnakeCaseNameConverter::new(None, true);
    let error = name_converter
        .denormalize("lastName", None, None, &require_snake_case())
        .unwrap_err();
    assert!(matches!(error.class, Class::UnexpectedProperty { .. }));
}
