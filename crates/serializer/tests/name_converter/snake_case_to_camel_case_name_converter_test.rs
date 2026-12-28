//! SnakeCaseToCamelCaseNameConverterTest.php at symfony/serializer. The
//! data come from `CamelCaseToSnakeCaseNameConverterTest::attributeProvider()`.
//!
//! Upstream: symfony/serializer Tests/NameConverter/SnakeCaseToCamelCaseNameConverterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::name_converter::{
    NameConverterInterface, REQUIRE_CAMEL_CASE_PROPERTIES, SnakeCaseToCamelCaseNameConverter,
};

use super::camel_case_to_snake_case_name_converter_test::{
    ATTRIBUTE_PROVIDER, names_ending_with_separators,
};

#[test]
fn testInterface() {
    let attribute_metadata = SnakeCaseToCamelCaseNameConverter::new(None, true);
    let _: &dyn NameConverterInterface = &attribute_metadata;
}

#[test]
fn testNormalize() {
    for (underscored, camel_cased, use_lower_camel_case) in ATTRIBUTE_PROVIDER {
        let name_converter = SnakeCaseToCamelCaseNameConverter::new(None, use_lower_camel_case);
        assert_eq!(
            name_converter
                .normalize(underscored, None, None, &PhpArray::new())
                .unwrap(),
            camel_cased
        );
    }
}

#[test]
fn testDenormalize() {
    for (underscored, camel_cased, use_lower_camel_case) in ATTRIBUTE_PROVIDER {
        let name_converter = SnakeCaseToCamelCaseNameConverter::new(None, use_lower_camel_case);
        assert_eq!(
            name_converter
                .denormalize(camel_cased, None, None, &PhpArray::new())
                .unwrap(),
            underscored
        );
    }
}

fn require_camel_case() -> PhpArray {
    let mut context = PhpArray::new();
    context.insert(REQUIRE_CAMEL_CASE_PROPERTIES, Value::Bool(true));
    context
}

#[test]
fn testDenormalizeWithContext() {
    let name_converter = SnakeCaseToCamelCaseNameConverter::new(None, true);
    let denormalized_value = name_converter
        .denormalize("lastName", None, None, &require_camel_case())
        .unwrap();
    assert_eq!(denormalized_value, "last_name");
}

#[test]
fn testErrorDenormalizeWithContext() {
    let name_converter = SnakeCaseToCamelCaseNameConverter::new(None, true);
    let error = name_converter
        .denormalize("last_name", None, None, &require_camel_case())
        .unwrap_err();
    assert!(matches!(error.class, Class::UnexpectedProperty { .. }));
}

#[test]
fn testNormalizeNamesEndingWithSeparators() {
    let converter = SnakeCaseToCamelCaseNameConverter::new(None, true);
    for (expected, property_name) in names_ending_with_separators() {
        let actual = converter
            .normalize(&property_name, None, None, &PhpArray::new())
            .unwrap();
        assert!(
            expected == actual,
            "{property_name:.20}: {actual:.40} is not {expected:.40}"
        );
    }
}
