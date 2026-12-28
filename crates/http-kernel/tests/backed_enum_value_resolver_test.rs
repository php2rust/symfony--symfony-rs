//! BackedEnumValueResolverTest.php at symfony/http-kernel v8.2.2, with
//! the `Suit` and `IntEnum` fixtures declared in an enum registry.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/BackedEnumValueResolverTest.php Tests/Fixtures/Suit.php Tests/Fixtures/IntEnum.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::backed_enum_value_resolver::BackedEnumValueResolver;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::exception::{HttpException, message_of};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

const SUIT: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Suit";
const INT_ENUM: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\IntEnum";

/// The fixtures' enums.
fn enums() -> Arc<Registry> {
    let mut registry = Registry::default();
    registry.define_enum(
        SUIT,
        [
            ("Hearts", "H"),
            ("Diamonds", "D"),
            ("Clubs", "C"),
            ("Spades", "S"),
        ]
        .into_iter()
        .map(|(name, value)| EnumCase::new(SUIT, name, Some(Value::string(value))))
        .collect(),
    );
    registry.define_enum(
        INT_ENUM,
        [("One", 1), ("Two", 2)]
            .into_iter()
            .map(|(name, value)| EnumCase::new(INT_ENUM, name, Some(Value::Int(value))))
            .collect(),
    );
    Arc::new(registry)
}

/// `Suit::Hearts`.
fn hearts(enums: &Registry) -> Value {
    enums.constant(&format!("{SUIT}::Hearts")).unwrap().clone()
}

/// `IntEnum::One`.
fn one(enums: &Registry) -> Value {
    enums.constant(&format!("{INT_ENUM}::One")).unwrap().clone()
}

/// `new Request([], [], $attributes)`.
fn create_request(attributes: Vec<(&str, Value)>) -> RequestHandle {
    let request = Handle::new(Request::default());
    request.with_mut(|r| {
        for (name, value) in attributes {
            r.attributes_mut().set(name, value);
        }
    });
    request
}

/// `new ArgumentMetadata($name, $type, $variadic, false, null)`.
fn create_argument_metadata(name: &str, type_name: &str, variadic: bool) -> ArgumentMetadata {
    ArgumentMetadata::simple(name, Some(type_name), variadic, false, Value::Null)
}

fn list(values: &[&str]) -> Value {
    let mut array = PhpArray::new();
    for value in values {
        array.push(Value::string(*value)).unwrap();
    }
    Value::Array(array)
}

/// `provideTestSupportsData()`.
fn provide_test_supports_data() -> Vec<(&'static str, RequestHandle, ArgumentMetadata, bool)> {
    vec![
        (
            "unsupported type",
            create_request(vec![("suit", Value::string("H"))]),
            create_argument_metadata("suit", "stdClass", false),
            false,
        ),
        (
            "supports from attributes",
            create_request(vec![("suit", Value::string("H"))]),
            create_argument_metadata("suit", SUIT, false),
            true,
        ),
        (
            "with null attribute value",
            create_request(vec![("suit", Value::Null)]),
            create_argument_metadata("suit", SUIT, false),
            true,
        ),
        (
            "without matching attribute",
            create_request(Vec::new()),
            create_argument_metadata("suit", SUIT, false),
            false,
        ),
        (
            "unsupported variadic",
            create_request(vec![("suit", list(&["H", "S"]))]),
            create_argument_metadata("suit", SUIT, true),
            false,
        ),
    ]
}

#[test]
fn testSupports() {
    for (name, request, metadata, expected_support) in provide_test_supports_data() {
        let resolver = BackedEnumValueResolver::new(enums());

        assert_eq!(
            usize::from(expected_support),
            resolver.resolve(&request, &metadata).unwrap().len(),
            "{name}"
        );
    }
}

#[test]
fn testResolve() {
    let enums = enums();
    let cases = vec![
        (
            "resolves from attributes",
            create_request(vec![("suit", Value::string("H"))]),
            create_argument_metadata("suit", SUIT, false),
            vec![hearts(&enums)],
        ),
        (
            "with null attribute value",
            create_request(vec![("suit", Value::Null)]),
            create_argument_metadata("suit", SUIT, false),
            vec![Value::Null],
        ),
        (
            "already resolved attribute value",
            create_request(vec![("suit", hearts(&enums))]),
            create_argument_metadata("suit", SUIT, false),
            vec![hearts(&enums)],
        ),
        (
            "int enum from int",
            create_request(vec![("suit", Value::Int(1))]),
            create_argument_metadata("suit", INT_ENUM, false),
            vec![one(&enums)],
        ),
        (
            "int enum from int string",
            create_request(vec![("suit", Value::string("1"))]),
            create_argument_metadata("suit", INT_ENUM, false),
            vec![one(&enums)],
        ),
        (
            "int enum from signed int string",
            create_request(vec![("suit", Value::string("+1"))]),
            create_argument_metadata("suit", INT_ENUM, false),
            vec![one(&enums)],
        ),
        (
            "int enum from zero-padded int string",
            create_request(vec![("suit", Value::string("01"))]),
            create_argument_metadata("suit", INT_ENUM, false),
            vec![one(&enums)],
        ),
    ];
    for (name, request, metadata, expected) in cases {
        let resolver = BackedEnumValueResolver::new(enums.clone());
        let results = resolver.resolve(&request, &metadata).unwrap();

        assert_eq!(expected.len(), results.len(), "{name}");
        for (expected, result) in expected.iter().zip(&results) {
            assert!(expected.identical(result), "{name}");
        }
    }
}

fn assert_not_found(request: &RequestHandle, metadata: &ArgumentMetadata, message: &str) {
    let resolver = BackedEnumValueResolver::new(enums());
    let e = resolver.resolve(request, metadata).unwrap_err();
    assert!(
        e.downcast_ref::<HttpException>()
            .is_some_and(|e| e.get_status_code() == 404)
    );
    assert!(
        message_of(&*e).to_string_lossy().contains(message),
        "{}",
        message_of(&*e).to_string_lossy()
    );
}

#[test]
fn testResolveThrowsNotFoundOnInvalidValue() {
    assert_not_found(
        &create_request(vec![("suit", Value::string("foo"))]),
        &create_argument_metadata("suit", SUIT, false),
        "Could not resolve the \"Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Suit $suit\" controller argument: \"foo\" is not a valid backing value for enum",
    );
}

#[test]
fn testResolveThrowsOnUnexpectedType() {
    assert_not_found(
        &create_request(vec![("suit", Value::Bool(false))]),
        &create_argument_metadata("suit", SUIT, false),
        "Could not resolve the \"Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Suit $suit\" controller argument: expecting an int or string, got \"bool\".",
    );
}

#[test]
fn testResolveThrowsOnTypeError() {
    assert_not_found(
        &create_request(vec![("suit", Value::string("value"))]),
        &create_argument_metadata("suit", INT_ENUM, false),
        "Could not resolve the \"Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\IntEnum $suit\" controller argument: Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\IntEnum::from(): Argument #1 ($value) must be of type int, string given",
    );
}

#[rstest]
#[case::float_with_fraction("1.5")]
#[case::float_with_zero_fraction("1.0")]
#[case::scientific_notation("1e0")]
#[case::leading_whitespace(" 1")]
#[case::trailing_whitespace("1 ")]
#[case::trailing_newline("1\n")]
#[case::positive_overflow("999999999999999999999999999999")]
#[case::negative_overflow("-999999999999999999999999999999")]
fn testResolveThrowsNotFoundOnNonIntegerNumericValue(#[case] value: &str) {
    assert_not_found(
        &create_request(vec![("suit", Value::string(value))]),
        &create_argument_metadata("suit", INT_ENUM, false),
        &format!(
            "Could not resolve the \"{INT_ENUM} $suit\" controller argument: \"{value}\" is not a valid backing value for enum \"{INT_ENUM}\"."
        ),
    );
}
