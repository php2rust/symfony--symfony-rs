//! BackedEnumNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/BackedEnumNormalizerTest.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::normalizer::backed_enum_normalizer::ALLOW_INVALID_VALUES;
use php2rs_rustfony_serializer::normalizer::{
    BackedEnumNormalizer, DenormalizerInterface, NormalizerInterface,
};
use php2rs_rustfony_serializer::php;
use rstest::rstest;

const STRING_BACKED: &str =
    "Symfony\\Component\\Serializer\\Tests\\Fixtures\\StringBackedEnumDummy";
const INTEGER_BACKED: &str =
    "Symfony\\Component\\Serializer\\Tests\\Fixtures\\IntegerBackedEnumDummy";
const UNIT: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\UnitEnumDummy";

/// The fixture enums: `StringBackedEnumDummy`, `IntegerBackedEnumDummy`
/// and `UnitEnumDummy`, each case as its singleton.
struct Enums {
    get: Object,
    success: Object,
    unit_get: Object,
}

static ENUMS: LazyLock<Enums> = LazyLock::new(|| {
    let string = php::register_enum(
        STRING_BACKED,
        &[
            ("GET".to_owned(), Some(Value::from("GET"))),
            ("OPTIONS".to_owned(), Some(Value::from("OPTIONS"))),
        ],
        &[],
    );
    let int = php::register_enum(
        INTEGER_BACKED,
        &[
            ("SUCCESS".to_owned(), Some(Value::Int(200))),
            ("NOT_FOUND".to_owned(), Some(Value::Int(404))),
        ],
        &[],
    );
    let unit = php::register_enum(UNIT, &[("GET".to_owned(), None)], &[]);
    Enums {
        get: string[0].clone(),
        success: int[0].clone(),
        unit_get: unit[0].clone(),
    }
});

fn supports_normalization(data: &Value) -> bool {
    BackedEnumNormalizer::new()
        .supports_normalization(data, None, &PhpArray::new())
        .unwrap()
}

fn supports_denormalization(ty: &str) -> bool {
    LazyLock::force(&ENUMS);
    BackedEnumNormalizer::new()
        .supports_denormalization(&Value::Null, ty, None, &PhpArray::new())
        .unwrap()
}

fn denormalize(
    data: Value,
    ty: &str,
    context: &PhpArray,
) -> php2rs_rustfony_serializer::Result<Value> {
    LazyLock::force(&ENUMS);
    BackedEnumNormalizer::new().denormalize(data, ty, None, context)
}

fn assert_same(expected: &Object, actual: &Value) {
    assert!(
        actual.identical(&Value::Object(expected.clone())),
        "{actual:?}"
    );
}

fn assert_not_normalizable(error: &php2rs_rustfony_serializer::Error, message: &str) {
    assert!(
        matches!(error.class, Class::NotNormalizableValue(_)),
        "{error:?}"
    );
    assert!(error.message.contains(message), "{}", error.message);
}

#[test]
fn testSupportsNormalization() {
    assert!(supports_normalization(&Value::Object(ENUMS.get.clone())));
    assert!(supports_normalization(&Value::Object(
        ENUMS.success.clone()
    )));
    assert!(!supports_normalization(&Value::Object(
        ENUMS.unit_get.clone()
    )));
    assert!(!supports_normalization(&StdClass::object(PhpArray::new())));
}

#[test]
fn testNormalize() {
    let normalizer = BackedEnumNormalizer::new();
    let normalize = |case: &Object| {
        normalizer
            .normalize(&Value::Object(case.clone()), None, &PhpArray::new())
            .unwrap()
    };
    assert!(normalize(&ENUMS.get).identical(&Value::from("GET")));
    assert!(normalize(&ENUMS.success).identical(&Value::Int(200)));
}

#[test]
fn testNormalizeBadObjectTypeThrowsException() {
    let error = BackedEnumNormalizer::new()
        .normalize(&StdClass::object(PhpArray::new()), None, &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException"));
}

#[test]
fn testSupportsDenormalization() {
    assert!(supports_denormalization(STRING_BACKED));
    assert!(supports_denormalization(INTEGER_BACKED));
    assert!(!supports_denormalization(UNIT));
    assert!(!supports_denormalization("stdClass"));
}

#[test]
fn testDenormalize() {
    let cases: [(&Object, Value, &str); 3] = [
        // string backed enum
        (&ENUMS.get, Value::from("GET"), STRING_BACKED),
        // int backed enum
        (&ENUMS.success, Value::Int(200), INTEGER_BACKED),
        // int backed enum with string value
        (&ENUMS.success, Value::from("200"), INTEGER_BACKED),
    ];
    for (expected, data, ty) in cases {
        assert_same(expected, &denormalize(data, ty, &PhpArray::new()).unwrap());
    }
}

#[test]
fn testDenormalizeNullValueThrowsException() {
    let error = denormalize(Value::Null, STRING_BACKED, &PhpArray::new()).unwrap_err();
    assert_not_normalizable(
        &error,
        "The data is neither an integer nor a string, you should pass an integer or a string",
    );
}

#[test]
fn testDenormalizeBooleanValueThrowsException() {
    let error = denormalize(Value::Bool(true), STRING_BACKED, &PhpArray::new()).unwrap_err();
    assert_not_normalizable(
        &error,
        "The data is neither an integer nor a string, you should pass an integer or a string",
    );
}

#[test]
fn testDenormalizeObjectThrowsException() {
    let error = denormalize(
        StdClass::object(PhpArray::new()),
        STRING_BACKED,
        &PhpArray::new(),
    )
    .unwrap_err();
    assert_not_normalizable(
        &error,
        "The data is neither an integer nor a string, you should pass an integer or a string",
    );
}

#[test]
fn testDenormalizeInvalidBackedTypeThrowsException() {
    let error = denormalize(Value::Int(8), STRING_BACKED, &PhpArray::new()).unwrap_err();
    assert_not_normalizable(&error, "The data must be of type string");
}

#[test]
fn testDenormalizeInvalidIntegerBackedValueThrowsException() {
    let error = denormalize(Value::Int(300), INTEGER_BACKED, &PhpArray::new()).unwrap_err();
    assert_not_normalizable(
        &error,
        "The data must be one of the following values: 200, 404",
    );
}

#[test]
fn testDenormalizeInvalidStringBackedValueThrowsException() {
    let error = denormalize(Value::from("POST"), STRING_BACKED, &PhpArray::new()).unwrap_err();
    assert_not_normalizable(
        &error,
        "The data must be one of the following values: \"GET\", \"OPTIONS\"",
    );
}

#[test]
fn testNormalizeShouldThrowExceptionForNonEnumObjects() {
    let error = BackedEnumNormalizer::new()
        .normalize(&Value::from("stdClass"), None, &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(
        error.message,
        "The data must belong to a backed enumeration."
    );
}

#[test]
fn testDenormalizeShouldThrowExceptionForNonEnumObjects() {
    let error = denormalize(Value::from("GET"), "stdClass", &PhpArray::new()).unwrap_err();
    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(
        error.message,
        "The data must belong to a backed enumeration."
    );
}

#[test]
fn testSupportsNormalizationShouldFailOnAnyPHPVersionForNonEnumObjects() {
    assert!(!supports_normalization(&StdClass::object(PhpArray::new())));
}

#[test]
fn testItUsesTryFromIfContextIsPassed() {
    let context = php_array![ALLOW_INVALID_VALUES => true];
    let null = |data: Value, ty: &str| {
        assert!(matches!(
            denormalize(data, ty, &context).unwrap(),
            Value::Null
        ));
    };
    null(Value::Int(1), INTEGER_BACKED);
    null(Value::from(""), INTEGER_BACKED);
    null(Value::Null, INTEGER_BACKED);

    assert_same(
        &ENUMS.success,
        &denormalize(Value::Int(200), INTEGER_BACKED, &context).unwrap(),
    );

    null(Value::Int(1), STRING_BACKED);
    null(Value::from("foo"), STRING_BACKED);
    null(Value::Null, STRING_BACKED);

    assert_same(
        &ENUMS.get,
        &denormalize(Value::from("GET"), STRING_BACKED, &context).unwrap(),
    );
}

#[test]
fn testDenormalizeInvalidValueWithAllowInvalidAndCollectErrorsReturnsNull() {
    let context = php_array![
        ALLOW_INVALID_VALUES => true,
        "not_normalizable_value_exceptions" => PhpArray::new(),
    ];
    assert!(matches!(
        denormalize(Value::from("invalid-value"), STRING_BACKED, &context).unwrap(),
        Value::Null
    ));
}

#[test]
fn testDenormalizeInvalidValueInConstructorContextThrowsPathAwareNotNormalizableValueException() {
    let error = denormalize(
        Value::from("invalid-value"),
        STRING_BACKED,
        &php_array!["has_constructor" => true, "deserialization_path" => "get"],
    )
    .unwrap_err();
    let Class::NotNormalizableValue(details) = &error.class else {
        panic!("{error:?}");
    };
    assert_eq!(details.path.as_deref(), Some("get"));
    assert_eq!(details.current_type.as_deref(), Some("string"));
    assert_eq!(details.expected_types, None);
    assert!(details.use_message_for_user);
    assert_eq!(
        error.message,
        "The data must be one of the following values: \"GET\", \"OPTIONS\""
    );
}

/// `provideLosslessIntEnumStrings()`.
#[rstest]
#[case::int_string("200")]
#[case::signed_int_string("+200")]
#[case::zero_padded_int_string("0200")]
#[case::exact_float_string("200.0")]
#[case::exact_scientific_notation("2e2")]
#[case::whitespace_padded(" 200 ")]
#[case::trailing_newline("200\n")]
fn testDenormalizeLosslessIntEnumStrings(#[case] data: &str) {
    assert_same(
        &ENUMS.success,
        &denormalize(Value::from(data), INTEGER_BACKED, &PhpArray::new()).unwrap(),
    );
}

/// `provideInvalidNumericIntEnumStrings()`.
#[rstest]
#[case::fractional_float_string("200.5")]
#[case::negative_fractional_float_string("-200.5")]
#[case::fractional_scientific_notation("2005e-1")]
#[case::float_max_overflow("9223372036854775807.0")]
#[case::scientific_notation_overflow("1e20")]
#[case::php_int_max_plus_1("9223372036854775808")]
fn testDenormalizeRejectsFractionalAndOutOfRangeNumericStrings(#[case] data: &str) {
    assert_eq!(
        Value::Null,
        denormalize(
            Value::from(data),
            INTEGER_BACKED,
            &php_array![ALLOW_INVALID_VALUES => true]
        )
        .unwrap()
    );

    let error = denormalize(Value::from(data), INTEGER_BACKED, &PhpArray::new()).unwrap_err();
    assert!(
        matches!(error.class, Class::NotNormalizableValue(_)),
        "{error:?}"
    );
}

#[test]
fn testDenormalizeFractionalNumericStringIntoStringBackedEnum() {
    let class = crate::declared::fixture("NumericStringBackedEnumDummy");
    crate::declared::declare();
    let case = php::enum_cases(&class).unwrap().remove(0);

    assert_same(
        &case,
        &denormalize(Value::from("1.5"), &class, &PhpArray::new()).unwrap(),
    );
}
