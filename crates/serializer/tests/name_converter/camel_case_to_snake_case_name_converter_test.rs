//! CamelCaseToSnakeCaseNameConverterTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/NameConverter/CamelCaseToSnakeCaseNameConverterTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::name_converter::{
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

#[test]
fn testNormalizeOnlyTheGivenAttributes() {
    let only =
        |name: &str| CamelCaseToSnakeCaseNameConverter::new(Some(vec![name.to_owned()]), true);
    let name_converter = only("fooBar");
    let other_name_converter = only("barBaz");
    let normalize = |converter: &CamelCaseToSnakeCaseNameConverter, name: &str| {
        converter
            .normalize(name, None, None, &PhpArray::new())
            .unwrap()
    };

    assert_eq!("foo_bar", normalize(&name_converter, "fooBar"));
    assert_eq!("barBaz", normalize(&name_converter, "barBaz"));
    assert_eq!("fooBar", normalize(&other_name_converter, "fooBar"));
    assert_eq!("bar_baz", normalize(&other_name_converter, "barBaz"));

    assert_eq!("foo_bar", normalize(&name_converter, "fooBar"));
    assert_eq!("barBaz", normalize(&name_converter, "barBaz"));
}

/// The Rust converter keeps no cache, so there is no cache size to check.
#[test]
fn testNormalizeKeepsConvertingAfterManyNames() {
    let name_converter = CamelCaseToSnakeCaseNameConverter::new(None, true);
    let normalize = |name: &str| {
        name_converter
            .normalize(name, None, None, &PhpArray::new())
            .unwrap()
    };

    for i in 0..2000 {
        assert_eq!(format!("name{i}_foo"), normalize(&format!("name{i}Foo")));
    }

    assert_eq!("foo_bar", normalize("fooBar"));
    assert_eq!("name1_foo", normalize("name1Foo"));
}

/// `provideNamesEndingWithSeparators()`: the converted and the given name.
pub fn names_ending_with_separators() -> Vec<(String, String)> {
    let separators = "_".repeat(100_000);
    let dots = format!("a{}", "_.".repeat(50000));
    vec![
        // at the end
        (format!("a{separators}"), format!("a{separators}")),
        // after a converted name
        (
            format!("fooBar{separators}"),
            format!("foo_bar{separators}"),
        ),
        (dots.clone(), dots),
        // only separators
        (separators.clone(), separators.clone()),
        // before a line feed
        (
            format!("a{separators}\nFooBar"),
            format!("a{separators}\n_foo_bar"),
        ),
        // short
        ("foo_Bar_._".to_owned(), "foo.bar_._".to_owned()),
    ]
}

#[test]
fn testDenormalizeNamesEndingWithSeparators() {
    let converter = CamelCaseToSnakeCaseNameConverter::new(None, true);
    for (expected, property_name) in names_ending_with_separators() {
        let actual = converter
            .denormalize(&property_name, None, None, &PhpArray::new())
            .unwrap();
        assert!(
            expected == actual,
            "{property_name:.20}: {actual:.40} is not {expected:.40}"
        );
    }
}
