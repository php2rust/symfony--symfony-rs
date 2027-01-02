//! QueryParameterValueResolverTest.php at symfony/http-kernel v8.2.2, on
//! `QueryParameterValueResolver`, with the `Suit` and `IntEnum` fixtures declared in an
//! enum registry. Names, cases and assertions are PHPUnit's.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/QueryParameterValueResolverTest.php Tests/Fixtures/Suit.php Tests/Fixtures/IntEnum.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::filter::{
    FILTER_DEFAULT, FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_REGEXP,
};
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::exception::{HttpException, instance_of, message_of};
use php2rs_rustfony_http_kernel::query_parameter_value_resolver::{
    MapQueryParameter, QueryParameterValueResolver,
};
use php2rs_rustfony_http_kernel::uid_value_resolver::{Uid, UidValue};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_uid::{Ulid, UlidClass, ulid};

const SUIT: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Suit";
const INT_ENUM: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\IntEnum";
const NEAR_MISS: &str = "Symfony\\Component\\HttpKernel\\Exception\\NearMissValueResolverException";
const ULID: &str = "01E439TP9XJZ9RPFH3T1PYBCR8";

/// The `Suit` fixture.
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

#[fixture]
fn resolver() -> QueryParameterValueResolver {
    QueryParameterValueResolver::new(enums())
}

/// `Suit::$case`, from the resolver's registry.
fn suit(resolver: &QueryParameterValueResolver, case: &str) -> Value {
    let request = request(vec![("s", Value::string(case_value(case)))]);
    let metadata = ArgumentMetadata::new(
        "s",
        Some(SUIT),
        false,
        false,
        Value::Null,
        false,
        vec![MapQueryParameter::new().object()],
        "n/a",
    );
    resolver.resolve(&request, &metadata).unwrap().remove(0)
}

fn case_value(case: &str) -> &'static str {
    match case {
        "Hearts" => "H",
        _ => "D",
    }
}

fn s(value: &str) -> Value {
    Value::string(value)
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn strings(values: &[&str]) -> Value {
    list(values.iter().map(|v| s(v)))
}

/// `Request::create('/', 'GET', $parameters)`.
fn request(parameters: Vec<(&str, Value)>) -> RequestHandle {
    let mut query = PhpArray::new();
    for (name, value) in parameters {
        query.insert(name, value);
    }
    Handle::new(
        Request::create_with(
            "/",
            Create {
                parameters: query,
                ..Create::default()
            },
        )
        .unwrap(),
    )
}

/// `new ArgumentMetadata($name, $type, $isVariadic, $hasDefaultValue,
/// false, $isNullable, [$attribute])`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "ArgumentMetadata's own constructor arguments"
)]
fn metadata(
    name: &str,
    type_name: &str,
    variadic: bool,
    has_default: bool,
    nullable: bool,
    attribute: MapQueryParameter,
) -> ArgumentMetadata {
    ArgumentMetadata::new(
        name,
        Some(type_name),
        variadic,
        has_default,
        Value::Bool(false),
        nullable,
        vec![attribute.object()],
        "n/a",
    )
}

fn attr() -> MapQueryParameter {
    MapQueryParameter::new()
}

fn regexp(filter: Option<i64>, flags: i64) -> MapQueryParameter {
    let mut options = PhpArray::new();
    options.insert("regexp", s("/John/"));
    MapQueryParameter {
        filter,
        flags,
        options,
        ..MapQueryParameter::new()
    }
}

fn with(filter: Option<i64>, flags: i64) -> MapQueryParameter {
    MapQueryParameter {
        filter,
        flags,
        ..MapQueryParameter::new()
    }
}

#[rstest]
fn testSkipWhenNoAttribute(resolver: QueryParameterValueResolver) {
    let metadata = ArgumentMetadata::new(
        "firstName",
        Some("string"),
        false,
        true,
        Value::Bool(false),
        false,
        Vec::new(),
        "n/a",
    );

    assert_eq!(
        resolver.resolve(&request(vec![]), &metadata).unwrap(),
        Vec::<Value>::new()
    );
}

/// What a case expects: plain values, or `Suit` cases by name.
enum Expected {
    Values(Vec<Value>),
    Suits(Vec<&'static str>),
    Uids(Vec<Uid>),
}

/// `Ulid::fromString($ulid)`.
fn ulid_from_string(text: &str) -> Uid {
    Uid::Ulid(Ulid::from_string_as(ulid::Static::Class(UlidClass::Ulid), text.as_bytes()).unwrap())
}

#[rstest]
#[case::parameter_found_and_array(
    vec![("ids", strings(&["1", "2"]))],
    metadata("ids", "array", false, false, false, attr()),
    Expected::Values(vec![strings(&["1", "2"])])
)]
#[case::parameter_found_and_array_variadic(
    vec![("ids", list([strings(&["1", "2"]), strings(&["2"])]))],
    metadata("ids", "array", true, false, false, attr()),
    Expected::Values(vec![strings(&["1", "2"]), strings(&["2"])])
)]
#[case::parameter_found_and_string(
    vec![("firstName", s("John"))],
    metadata("firstName", "string", false, false, false, attr()),
    Expected::Values(vec![s("John")])
)]
#[case::parameter_found_and_string_variadic(
    vec![("ids", strings(&["1", "2"]))],
    metadata("ids", "string", true, false, false, attr()),
    Expected::Values(vec![s("1"), s("2")])
)]
#[case::parameter_found_and_string_with_regexp_filter_that_matches(
    vec![("firstName", s("John"))],
    metadata("firstName", "string", false, false, false, regexp(None, 0)),
    Expected::Values(vec![s("John")])
)]
#[case::parameter_found_and_string_with_regexp_filter_that_falls_back_to_null_on_failure(
    vec![("firstName", s("Fabien"))],
    metadata("firstName", "string", false, false, false, regexp(None, FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![Value::Null])
)]
#[case::parameter_found_and_string_variadic_with_regexp_filter_that_matches(
    vec![("firstName", strings(&["John", "John"]))],
    metadata("firstName", "string", true, false, false, regexp(None, 0)),
    Expected::Values(vec![s("John"), s("John")])
)]
#[case::parameter_found_and_string_variadic_with_regexp_filter_that_falls_back_to_null_on_failure(
    vec![("firstName", strings(&["John", "Fabien"]))],
    metadata("firstName", "string", true, false, false, regexp(None, FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![s("John")])
)]
#[case::parameter_found_and_integer(
    vec![("age", s("123"))],
    metadata("age", "int", false, false, false, attr()),
    Expected::Values(vec![Value::Int(123)])
)]
#[case::parameter_found_and_integer_variadic(
    vec![("age", strings(&["123", "222"]))],
    metadata("age", "int", true, false, false, attr()),
    Expected::Values(vec![Value::Int(123), Value::Int(222)])
)]
#[case::parameter_found_and_float(
    vec![("price", s("10.99"))],
    metadata("price", "float", false, false, false, attr()),
    Expected::Values(vec![Value::Float(10.99)])
)]
#[case::parameter_found_and_float_variadic(
    vec![("price", strings(&["10.99e2", "5.99"]))],
    metadata("price", "float", true, false, false, attr()),
    Expected::Values(vec![Value::Float(1099.0), Value::Float(5.99)])
)]
#[case::parameter_found_and_boolean_yes(
    vec![("isVerified", s("yes"))],
    metadata("isVerified", "bool", false, false, false, attr()),
    Expected::Values(vec![Value::Bool(true)])
)]
#[case::parameter_found_and_boolean_yes_variadic(
    vec![("isVerified", strings(&["yes", "yes"]))],
    metadata("isVerified", "bool", true, false, false, attr()),
    Expected::Values(vec![Value::Bool(true), Value::Bool(true)])
)]
#[case::parameter_found_and_boolean_true(
    vec![("isVerified", s("true"))],
    metadata("isVerified", "bool", false, false, false, attr()),
    Expected::Values(vec![Value::Bool(true)])
)]
#[case::parameter_found_and_boolean_1(
    vec![("isVerified", s("1"))],
    metadata("isVerified", "bool", false, false, false, attr()),
    Expected::Values(vec![Value::Bool(true)])
)]
#[case::parameter_found_and_boolean_no(
    vec![("isVerified", s("no"))],
    metadata("isVerified", "bool", false, false, false, attr()),
    Expected::Values(vec![Value::Bool(false)])
)]
#[case::parameter_found_and_backing_value(
    vec![("suit", s("H"))],
    metadata("suit", SUIT, false, false, false, attr()),
    Expected::Suits(vec!["Hearts"])
)]
#[case::parameter_found_and_backing_value_variadic(
    vec![("suits", strings(&["H", "D"]))],
    metadata("suits", SUIT, true, false, false, attr()),
    Expected::Suits(vec!["Hearts", "Diamonds"])
)]
#[case::parameter_found_and_backing_value_not_int_nor_string_that_fallbacks_to_null_on_failure(
    vec![("suit", Value::Int(1))],
    metadata("suit", SUIT, false, false, false, with(Some(FILTER_VALIDATE_BOOL), FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![Value::Null])
)]
#[case::parameter_found_and_value_not_valid_backing_value_that_falls_back_to_null_on_failure(
    vec![("suit", s("B"))],
    metadata("suit", SUIT, false, false, false, with(None, FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![Value::Null])
)]
#[case::parameter_found_and_backing_type_variadic_and_at_least_one_backing_value_not_int_nor_string_that_fallbacks_to_null_on_failure(
    vec![("suits", strings(&["1", "D"]))],
    metadata("suits", SUIT, false, false, false, with(None, FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![Value::Null])
)]
#[case::parameter_found_and_backing_type_variadic_and_at_least_one_value_not_valid_backing_value_that_falls_back_to_null_on_failure(
    vec![("suits", strings(&["B", "D"]))],
    metadata("suits", SUIT, false, false, false, with(None, FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![Value::Null])
)]
#[case::parameter_not_found_but_nullable(
    vec![],
    metadata("firstName", "string", false, false, true, attr()),
    Expected::Values(vec![])
)]
#[case::parameter_not_found_but_optional(
    vec![],
    metadata("firstName", "string", false, true, false, attr()),
    Expected::Values(vec![])
)]
#[case::parameter_found_and_ulid(
    vec![("groupId", s("01E439TP9XJZ9RPFH3T1PYBCR8"))],
    metadata("groupId", UlidClass::Ulid.name(), false, true, false, attr()),
    Expected::Uids(vec![ulid_from_string("01E439TP9XJZ9RPFH3T1PYBCR8")])
)]
#[case::parameter_found_and_int_backing_value_with_custom_filter(
    vec![("status", s("2"))],
    metadata("status", INT_ENUM, false, false, false, with(Some(FILTER_DEFAULT), 0)),
    Expected::Values(vec![enums().constant(&format!("{INT_ENUM}::Two")).unwrap().clone()])
)]
#[case::parameter_found_and_int_backing_value_with_custom_filter_falling_back_to_null_on_non_numeric_string(
    vec![("status", s("abc"))],
    metadata("status", INT_ENUM, false, false, false, with(Some(FILTER_DEFAULT), FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![Value::Null])
)]
#[case::parameter_found_and_int_backing_value_with_custom_filter_falling_back_to_null_on_fractional_string(
    vec![("status", s("1.5"))],
    metadata("status", INT_ENUM, false, false, false, with(Some(FILTER_DEFAULT), FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![Value::Null])
)]
#[case::parameter_found_and_invalid_ulid_that_falls_back_to_null_on_failure(
    vec![("groupId", s("not-a-ulid"))],
    metadata("groupId", UlidClass::Ulid.name(), false, false, true, with(None, FILTER_NULL_ON_FAILURE)),
    Expected::Values(vec![Value::Null])
)]
#[case::parameter_found_and_ulid_variadic_and_at_least_one_invalid_value_that_falls_back_to_null_on_failure(
    vec![("groupIds", strings(&[ULID, "not-a-ulid"]))],
    metadata("groupIds", UlidClass::Ulid.name(), true, false, false, with(None, FILTER_NULL_ON_FAILURE)),
    Expected::Uids(vec![ulid_from_string(ULID)])
)]
fn testResolvingSuccessfully(
    resolver: QueryParameterValueResolver,
    #[case] parameters: Vec<(&str, Value)>,
    #[case] metadata: ArgumentMetadata,
    #[case] expected: Expected,
) {
    let resolved = resolver.resolve(&request(parameters), &metadata).unwrap();
    let expected = match expected {
        Expected::Values(values) => values,
        Expected::Suits(names) => names.into_iter().map(|n| suit(&resolver, n)).collect(),
        Expected::Uids(uids) => {
            // `assertEquals()` of uid objects: their class and `$uid`.
            assert_eq!(
                resolved.iter().map(UidValue::of).collect::<Vec<_>>(),
                uids.into_iter().map(Some).collect::<Vec<_>>()
            );
            return;
        }
    };

    assert_eq!(resolved, expected);
}

#[rstest]
fn testStagingArgumentTypesItCannotBuild(resolver: QueryParameterValueResolver) {
    let request = request(vec![("standardClass", s("test"))]);
    let metadata = metadata("standardClass", "stdClass", false, false, false, attr());

    let e = resolver.resolve(&request, &metadata).unwrap_err();

    assert_eq!(
        (
            instance_of(e.as_ref(), NEAR_MISS),
            message_of(e.as_ref())
        ),
        (
            true,
            "#[MapQueryParameter] cannot build controller argument \"$standardClass\" of type \"stdClass\" by itself; no resolver converted the staged value.".into()
        )
    );
    // the raw value is left in the attributes for a type-aware resolver
    // further down the chain
    assert_eq!(
        s("test"),
        request.with(|r| r.attributes().get("standardClass", Value::Null))
    );
}

#[rstest]
fn testStagingRejectsAnArrayValue(resolver: QueryParameterValueResolver) {
    let request = request(vec![("standardClass", strings(&["test"]))]);
    let metadata = metadata("standardClass", "stdClass", false, false, false, attr());

    let e = resolver.resolve(&request, &metadata).unwrap_err();
    let exception = e.downcast_ref::<HttpException>().unwrap();

    assert_eq!(
        (exception.get_status_code(), message_of(e.as_ref())),
        (404, "Invalid query parameter \"standardClass\".".into())
    );
    assert!(!request.with(|r| r.attributes().has("standardClass")));
}

#[rstest]
#[case::nullable(false, true, Value::Null)]
#[case::with_default(true, false, Value::Bool(false))]
fn testMissingParameterForAStagedArgumentType(
    resolver: QueryParameterValueResolver,
    #[case] has_default: bool,
    #[case] nullable: bool,
    #[case] expected: Value,
) {
    let metadata = metadata(
        "standardClass",
        "stdClass",
        false,
        has_default,
        nullable,
        attr(),
    );

    assert_eq!(
        vec![expected],
        resolver.resolve(&request(Vec::new()), &metadata).unwrap()
    );
}

#[rstest]
fn testResolvingVariadicOfUnsupportedType(resolver: QueryParameterValueResolver) {
    let request = request(vec![("standardClass", s("test"))]);
    let metadata = metadata("standardClass", "stdClass", true, false, false, attr());

    let e = resolver.resolve(&request, &metadata).unwrap_err();

    assert_eq!(
        (
            instance_of(e.as_ref(), "LogicException"),
            message_of(e.as_ref())
        ),
        (
            true,
            "#[MapQueryParameter] cannot be used on controller argument \"...$standardClass\" of type \"stdClass\"; one of array, string, int, float, bool, uid or \\BackedEnum should be used.".into()
        )
    );
}

#[rstest]
#[case::parameter_found_and_array_variadic_with_parameter_not_array_failure(
    vec![("ids", list([strings(&["1", "2"]), s("1")]))],
    metadata("ids", "array", true, false, false, attr()),
    (404, "Invalid query parameter \"ids\".")
)]
#[case::parameter_found_and_string_with_regexp_filter_that_does_not_match(
    vec![("firstName", s("Fabien"))],
    metadata("firstName", "string", false, false, false, regexp(Some(FILTER_VALIDATE_REGEXP), 0)),
    (404, "Invalid query parameter \"firstName\".")
)]
#[case::parameter_found_and_string_variadic_with_regexp_filter_that_does_not_match(
    vec![("firstName", strings(&["Fabien"]))],
    metadata("firstName", "string", true, false, false, regexp(Some(FILTER_VALIDATE_REGEXP), 0)),
    (404, "Invalid query parameter \"firstName\".")
)]
#[case::parameter_found_and_boolean_invalid(
    vec![("isVerified", s("whatever"))],
    metadata("isVerified", "bool", false, false, false, attr()),
    (404, "Invalid query parameter \"isVerified\".")
)]
#[case::parameter_found_and_backing_value_not_int_nor_string(
    vec![("suit", Value::Int(1))],
    metadata("suit", SUIT, false, false, false, with(Some(FILTER_VALIDATE_BOOL), 0)),
    (404, "Invalid query parameter \"suit\".")
)]
#[case::parameter_found_and_value_not_valid_backing_value(
    vec![("suit", s("B"))],
    metadata("suit", SUIT, false, false, false, attr()),
    (404, "Invalid query parameter \"suit\".")
)]
#[case::parameter_found_and_backing_type_variadic_and_at_least_one_backing_value_not_int_nor_string(
    vec![("suits", list([Value::Int(1), s("D")]))],
    metadata("suits", SUIT, false, false, false, with(Some(FILTER_VALIDATE_BOOL), 0)),
    (404, "Invalid query parameter \"suits\".")
)]
#[case::parameter_found_and_backing_type_variadic_and_at_least_one_value_not_valid_backing_value(
    vec![("suits", strings(&["B", "D"]))],
    metadata("suits", SUIT, false, false, false, attr()),
    (404, "Invalid query parameter \"suits\".")
)]
#[case::parameter_not_found(
    vec![],
    metadata("firstName", "string", false, false, false, attr()),
    (404, "Missing query parameter \"firstName\".")
)]
#[case::parameter_not_found_with_custom_validation_failed_status_code(
    vec![],
    metadata("firstName", "string", false, false, false, MapQueryParameter {
        validation_failed_status_code: 400,
        ..MapQueryParameter::new()
    }),
    (400, "Missing query parameter \"firstName\".")
)]
#[case::parameter_found_and_int_backing_enum_with_custom_filter_and_non_numeric_string(
    vec![("status", s("abc"))],
    metadata("status", INT_ENUM, false, false, false, with(Some(FILTER_DEFAULT), 0)),
    (404, "Invalid query parameter \"status\".")
)]
#[case::parameter_found_and_int_backing_enum_with_custom_filter_and_fractional_string(
    vec![("status", s("1.5"))],
    metadata("status", INT_ENUM, false, false, false, with(Some(FILTER_DEFAULT), 0)),
    (404, "Invalid query parameter \"status\".")
)]
#[case::parameter_found_and_int_backing_enum_with_custom_filter_and_float_string(
    vec![("status", s("1.0"))],
    metadata("status", INT_ENUM, false, false, false, with(Some(FILTER_DEFAULT), 0)),
    (404, "Invalid query parameter \"status\".")
)]
#[case::parameter_found_and_int_backing_enum_with_custom_filter_and_overflow_string(
    vec![("status", s("9223372036854775807.0"))],
    metadata("status", INT_ENUM, false, false, false, with(Some(FILTER_DEFAULT), 0)),
    (404, "Invalid query parameter \"status\".")
)]
#[case::parameter_found_and_invalid_ulid(
    vec![("groupId", s("not-a-ulid"))],
    metadata("groupId", UlidClass::Ulid.name(), false, false, false, attr()),
    (404, "Invalid query parameter \"groupId\".")
)]
#[case::parameter_found_and_ulid_given_as_an_array(
    vec![("groupId", strings(&[ULID]))],
    metadata("groupId", UlidClass::Ulid.name(), false, false, false, attr()),
    (404, "Invalid query parameter \"groupId\".")
)]
#[case::parameter_found_and_ulid_variadic_and_at_least_one_invalid_value(
    vec![("groupIds", strings(&[ULID, "not-a-ulid"]))],
    metadata("groupIds", UlidClass::Ulid.name(), true, false, false, attr()),
    (404, "Invalid query parameter \"groupIds\".")
)]
#[case::parameter_found_and_ulid_variadic_and_at_least_one_value_given_as_an_array(
    vec![("groupIds", list([s(ULID), strings(&[ULID])]))],
    metadata("groupIds", UlidClass::Ulid.name(), true, false, false, attr()),
    (404, "Invalid query parameter \"groupIds\".")
)]
fn testResolvingWithInvalidOrMissingArgument(
    resolver: QueryParameterValueResolver,
    #[case] parameters: Vec<(&str, Value)>,
    #[case] metadata: ArgumentMetadata,
    #[case] expected_exception: (i64, &str),
) {
    let e = resolver
        .resolve(&request(parameters), &metadata)
        .unwrap_err();
    let exception = e.downcast_ref::<HttpException>().unwrap();

    assert_eq!(
        (exception.get_status_code(), message_of(e.as_ref())),
        (expected_exception.0, expected_exception.1.into())
    );
}
