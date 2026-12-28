//! DateTimeZoneNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/DateTimeZoneNormalizerTest.php

use php2rs_compatibility_tools::date::object::zone_of;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::normalizer::{
    DateTimeZoneNormalizer, DenormalizerInterface, NormalizerInterface,
};

fn zone(name: &str) -> Value {
    Value::new_object(DateTimeZone::new(name).unwrap())
}

fn denormalize(data: Value, context: &PhpArray) -> php2rs_rustfony_serializer::Result<Value> {
    DateTimeZoneNormalizer::new().denormalize(data, "DateTimeZone", None, context)
}

fn is_not_normalizable(error: &php2rs_rustfony_serializer::Error) -> bool {
    matches!(error.class, Class::NotNormalizableValue(_))
}

#[test]
fn testSupportsNormalization() {
    let normalizer = DateTimeZoneNormalizer::new();
    let supports = |data: &Value| {
        normalizer
            .supports_normalization(data, None, &PhpArray::new())
            .unwrap()
    };
    assert!(supports(&zone("UTC")));
    assert!(!supports(&Value::new_object(DateTimeImmutable::now())));
    assert!(!supports(&StdClass::object(PhpArray::new())));
}

#[test]
fn testNormalize() {
    let normalizer = DateTimeZoneNormalizer::new();
    for name in ["UTC", "Asia/Tokyo"] {
        assert_eq!(
            normalizer
                .normalize(&zone(name), None, &PhpArray::new())
                .unwrap(),
            Value::from(name)
        );
    }
}

#[test]
fn testNormalizeBadObjectTypeThrowsException() {
    let error = DateTimeZoneNormalizer::new()
        .normalize(&StdClass::object(PhpArray::new()), None, &PhpArray::new())
        .unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
}

#[test]
fn testSupportsDenormalization() {
    let normalizer = DateTimeZoneNormalizer::new();
    let supports = |ty: &str| {
        normalizer
            .supports_denormalization(&Value::Null, ty, None, &PhpArray::new())
            .unwrap()
    };
    assert!(supports("DateTimeZone"));
    assert!(!supports("DateTimeImmutable"));
    assert!(!supports("stdClass"));
}

#[test]
fn testDenormalize() {
    for name in ["UTC", "Asia/Tokyo"] {
        let zone = zone_of(&denormalize(Value::from(name), &PhpArray::new()).unwrap()).unwrap();
        assert_eq!(zone, DateTimeZone::new(name).unwrap());
    }
}

#[test]
fn testDenormalizeIntegerOffset() {
    let zone = zone_of(&denormalize(Value::Int(-5), &PhpArray::new()).unwrap()).unwrap();
    assert_eq!(zone.get_name(), "-05:00");
}

#[test]
fn testDenormalizeNullTimeZoneThrowsException() {
    let error = denormalize(Value::Null, &PhpArray::new()).unwrap_err();
    assert!(is_not_normalizable(&error));
}

#[test]
fn testDenormalizeBadTimeZoneThrowsException() {
    let error = denormalize(Value::from("Jupiter/Europa"), &PhpArray::new()).unwrap_err();
    assert!(is_not_normalizable(&error));
}

#[test]
fn testDenormalizeArrayThrowsException() {
    let error = denormalize(
        Value::Array(PhpArray::new()),
        &php_array!["deserialization_path" => "timezone"],
    )
    .unwrap_err();
    let Class::NotNormalizableValue(details) = &error.class else {
        panic!("a NotNormalizableValueException");
    };
    assert_eq!(details.current_type.as_deref(), Some("array"));
    assert_eq!(details.expected_types, Some(vec!["string".to_owned()]));
    assert_eq!(details.path.as_deref(), Some("timezone"));
    assert_eq!(
        error.get_message(),
        "The data is either not a string or an empty string, you should pass a string that can be parsed as a DateTimeZone."
    );
}

#[test]
fn testDenormalizeInvalidObjectThrowsException() {
    let error = denormalize(StdClass::object(PhpArray::new()), &PhpArray::new()).unwrap_err();
    assert!(is_not_normalizable(&error));
}

#[test]
fn testDenormalizeNullByteThrowsException() {
    let error = denormalize(Value::from("UTC\0"), &PhpArray::new()).unwrap_err();
    assert!(is_not_normalizable(&error));
}
