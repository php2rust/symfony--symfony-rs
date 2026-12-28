//! UidNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/UidNormalizerTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::normalizer::uid_normalizer::UidNormalizer;
use php2rs_rustfony_serializer::normalizer::{DenormalizerInterface, NormalizerInterface};
use php2rs_rustfony_serializer::php;
use php2rs_rustfony_serializer::uid::{self, Parent, Uid, UidObject};
use rstest::{fixture, rstest};
use symfony_uid::{Ulid, Uuid};

const NS: &str = "Symfony\\Component\\Uid\\";

/// `Symfony\Component\Serializer\Tests\Normalizer\TestCustomUid`.
const TEST_CUSTOM_UID: &str = "Symfony\\Component\\Serializer\\Tests\\Normalizer\\TestCustomUid";

/// `Symfony\Component\Serializer\Tests\Normalizer\TestAbstractCustomUid`.
const TEST_ABSTRACT_CUSTOM_UID: &str =
    "Symfony\\Component\\Serializer\\Tests\\Normalizer\\TestAbstractCustomUid";

/// `setUp()`, with the test file's classes declared.
#[fixture]
fn normalizer() -> UidNormalizer {
    uid::declare_subclass(TEST_CUSTOM_UID, Parent::Ulid, false);
    uid::declare_subclass(TEST_ABSTRACT_CUSTOM_UID, Parent::Ulid, true);
    UidNormalizer::default()
}

/// A class name of the test: the short names are symfony/uid's.
fn class(name: &str) -> String {
    if name.contains('\\') {
        name.to_owned()
    } else {
        format!("{NS}{name}")
    }
}

/// `$class::fromString($uid)`.
fn from_string(name: &str, text: &str) -> Result<Value, php2rs_compatibility_tools::value::Thrown> {
    php::call_static(&class(name), "fromString", &php_array![0 => text])
}

fn uuid(uuid: Uuid) -> Value {
    UidObject::value(Uid::Uuid(uuid))
}

fn context(format: Option<&str>) -> PhpArray {
    format.map_or_else(
        PhpArray::new,
        |format| php_array!["uid_normalization_format" => format],
    )
}

/// `assertEquals()` of two uid objects: the same class and properties.
fn assert_equals(expected: &Value, actual: &Value) {
    let (expected, actual) = (expected.as_object().unwrap(), actual.as_object().unwrap());
    assert_eq!(
        (expected.class(), expected.properties()),
        (actual.class(), actual.properties())
    );
}

#[rstest]
fn testSupportsNormalization(normalizer: UidNormalizer) {
    let supports = |data: Value| {
        normalizer
            .supports_normalization(&data, None, &PhpArray::new())
            .unwrap()
    };
    assert!(supports(uuid(Uuid::v1())));
    assert!(supports(uuid(Uuid::v3(&Uuid::v1(), b"foo"))));
    assert!(supports(uuid(Uuid::v4())));
    assert!(supports(uuid(Uuid::v5(&Uuid::v1(), b"foo"))));
    assert!(supports(uuid(Uuid::v6().unwrap())));
    assert!(supports(UidObject::value(Uid::Ulid(
        Ulid::new(None).unwrap()
    ))));
    assert!(!supports(StdClass::object(PhpArray::new())));
}

#[rstest]
#[case::uuid_v1_default(
    "9b7541de-6f87-11ea-ab3c-9da9a81562fc",
    "UuidV1",
    "9b7541de-6f87-11ea-ab3c-9da9a81562fc",
    None
)]
#[case::uuid_v3_default(
    "e576629b-ff34-3642-9c08-1f5219f0d45b",
    "UuidV3",
    "e576629b-ff34-3642-9c08-1f5219f0d45b",
    None
)]
#[case::uuid_v4_default(
    "4126dbc1-488e-4f6e-aadd-775dcbac482e",
    "UuidV4",
    "4126dbc1-488e-4f6e-aadd-775dcbac482e",
    None
)]
#[case::uuid_v5_default(
    "18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22",
    "UuidV5",
    "18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22",
    None
)]
#[case::uuid_v6_default(
    "1ea6ecef-eb9a-66fe-b62b-957b45f17e43",
    "UuidV6",
    "1ea6ecef-eb9a-66fe-b62b-957b45f17e43",
    None
)]
#[case::ulid_default(
    "01E4BYF64YZ97MDV6RH0HAMN6X",
    "Ulid",
    "01E4BYF64YZ97MDV6RH0HAMN6X",
    None
)]
#[case::uuid_v1_canonical(
    "9b7541de-6f87-11ea-ab3c-9da9a81562fc",
    "UuidV1",
    "9b7541de-6f87-11ea-ab3c-9da9a81562fc",
    Some("canonical")
)]
#[case::uuid_v3_canonical(
    "e576629b-ff34-3642-9c08-1f5219f0d45b",
    "UuidV3",
    "e576629b-ff34-3642-9c08-1f5219f0d45b",
    Some("canonical")
)]
#[case::uuid_v4_canonical(
    "4126dbc1-488e-4f6e-aadd-775dcbac482e",
    "UuidV4",
    "4126dbc1-488e-4f6e-aadd-775dcbac482e",
    Some("canonical")
)]
#[case::uuid_v5_canonical(
    "18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22",
    "UuidV5",
    "18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22",
    Some("canonical")
)]
#[case::uuid_v6_canonical(
    "1ea6ecef-eb9a-66fe-b62b-957b45f17e43",
    "UuidV6",
    "1ea6ecef-eb9a-66fe-b62b-957b45f17e43",
    Some("canonical")
)]
#[case::ulid_canonical(
    "01E4BYF64YZ97MDV6RH0HAMN6X",
    "Ulid",
    "01E4BYF64YZ97MDV6RH0HAMN6X",
    Some("canonical")
)]
#[case::uuid_v1_base58(
    "LCQS8f2p5SDSiAt9V7ZYnF",
    "UuidV1",
    "9b7541de-6f87-11ea-ab3c-9da9a81562fc",
    Some("base58")
)]
#[case::uuid_v3_base58(
    "VLRwe3qfi66uUAE3mYQ4Dp",
    "UuidV3",
    "e576629b-ff34-3642-9c08-1f5219f0d45b",
    Some("base58")
)]
#[case::uuid_v4_base58(
    "93d88pS3fdrDXNR2XxU9nu",
    "UuidV4",
    "4126dbc1-488e-4f6e-aadd-775dcbac482e",
    Some("base58")
)]
#[case::uuid_v5_base58(
    "44epMFQYZ9byVSGis5dofo",
    "UuidV5",
    "18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22",
    Some("base58")
)]
#[case::uuid_v6_base58(
    "4nXtvo2iuyYefrqTMhvogn",
    "UuidV6",
    "1ea6ecef-eb9a-66fe-b62b-957b45f17e43",
    Some("base58")
)]
#[case::ulid_base58(
    "1BKuy2YWf8Yf9vSkA2wDpg",
    "Ulid",
    "01E4BYF64YZ97MDV6RH0HAMN6X",
    Some("base58")
)]
#[case::uuid_v1_base32(
    "4VEN0XWVW727NAPF4XN6M1ARQW",
    "UuidV1",
    "9b7541de-6f87-11ea-ab3c-9da9a81562fc",
    Some("base32")
)]
#[case::uuid_v3_base32(
    "75ESH9QZSM6S19R20ZA8CZ1N2V",
    "UuidV3",
    "e576629b-ff34-3642-9c08-1f5219f0d45b",
    Some("base32")
)]
#[case::uuid_v4_base32(
    "214VDW2J4E9XQANQBQBQ5TRJ1E",
    "UuidV4",
    "4126dbc1-488e-4f6e-aadd-775dcbac482e",
    Some("base32")
)]
#[case::uuid_v5_base32(
    "0RSQSX7TGVBCHTKHA0NF8E5QS2",
    "UuidV5",
    "18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22",
    Some("base32")
)]
#[case::uuid_v6_base32(
    "0YMVPEZTWTCVZBCAWNFD2Z2ZJ3",
    "UuidV6",
    "1ea6ecef-eb9a-66fe-b62b-957b45f17e43",
    Some("base32")
)]
#[case::ulid_base32(
    "01E4BYF64YZ97MDV6RH0HAMN6X",
    "Ulid",
    "01E4BYF64YZ97MDV6RH0HAMN6X",
    Some("base32")
)]
#[case::uuid_v1_rfc4122(
    "9b7541de-6f87-11ea-ab3c-9da9a81562fc",
    "UuidV1",
    "9b7541de-6f87-11ea-ab3c-9da9a81562fc",
    Some("rfc4122")
)]
#[case::uuid_v3_rfc4122(
    "e576629b-ff34-3642-9c08-1f5219f0d45b",
    "UuidV3",
    "e576629b-ff34-3642-9c08-1f5219f0d45b",
    Some("rfc4122")
)]
#[case::uuid_v4_rfc4122(
    "4126dbc1-488e-4f6e-aadd-775dcbac482e",
    "UuidV4",
    "4126dbc1-488e-4f6e-aadd-775dcbac482e",
    Some("rfc4122")
)]
#[case::uuid_v5_rfc4122(
    "18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22",
    "UuidV5",
    "18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22",
    Some("rfc4122")
)]
#[case::uuid_v6_rfc4122(
    "1ea6ecef-eb9a-66fe-b62b-957b45f17e43",
    "UuidV6",
    "1ea6ecef-eb9a-66fe-b62b-957b45f17e43",
    Some("rfc4122")
)]
#[case::ulid_rfc4122(
    "017117e7-989e-fa4f-46ec-d88822aa54dd",
    "Ulid",
    "01E4BYF64YZ97MDV6RH0HAMN6X",
    Some("rfc4122")
)]
fn testNormalize(
    normalizer: UidNormalizer,
    #[case] expected: &str,
    #[case] uid_class: &str,
    #[case] text: &str,
    #[case] uid_format: Option<&str>,
) {
    let uid = from_string(uid_class, text).unwrap();
    assert_eq!(
        normalizer
            .normalize(&uid, None, &context(uid_format))
            .unwrap(),
        Value::from(expected)
    );
}

#[rstest]
#[case::uuid_v1("9b7541de-6f87-11ea-ab3c-9da9a81562fc", "UuidV1")]
#[case::uuid_v3("e576629b-ff34-3642-9c08-1f5219f0d45b", "UuidV3")]
#[case::uuid_v4("4126dbc1-488e-4f6e-aadd-775dcbac482e", "UuidV4")]
#[case::uuid_v5("18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22", "UuidV5")]
#[case::uuid_v6("1ea6ecef-eb9a-66fe-b62b-957b45f17e43", "UuidV6")]
#[case::ulid("01E4BYF64YZ97MDV6RH0HAMN6X", "Ulid")]
#[case::custom_uid("01FPT3YXZXJ1J437FES7CR5BCB", TEST_CUSTOM_UID)]
fn testSupportsDenormalization(
    normalizer: UidNormalizer,
    #[case] uuid_string: &str,
    #[case] uid_class: &str,
) {
    assert!(
        normalizer
            .supports_denormalization(
                &Value::from(uuid_string),
                &class(uid_class),
                None,
                &PhpArray::new()
            )
            .unwrap()
    );
}

#[rstest]
fn testSupportsDenormalizationForNonUid(normalizer: UidNormalizer) {
    assert!(
        !normalizer
            .supports_denormalization(&Value::from("foo"), "stdClass", None, &PhpArray::new())
            .unwrap()
    );
}

#[rstest]
fn testSupportOurAbstractUid(normalizer: UidNormalizer) {
    assert!(
        !normalizer
            .supports_denormalization(
                &Value::from("1ea6ecef-eb9a-66fe-b62b-957b45f17e43"),
                &class("AbstractUid"),
                None,
                &PhpArray::new()
            )
            .unwrap()
    );
}

#[rstest]
fn testSupportCustomAbstractUid(normalizer: UidNormalizer) {
    assert!(
        normalizer
            .supports_denormalization(
                &Value::from("ccc"),
                TEST_ABSTRACT_CUSTOM_UID,
                None,
                &PhpArray::new()
            )
            .unwrap()
    );
}

#[rstest]
#[case::uuid_v1("9b7541de-6f87-11ea-ab3c-9da9a81562fc", "UuidV1")]
#[case::uuid_v3("e576629b-ff34-3642-9c08-1f5219f0d45b", "UuidV3")]
#[case::uuid_v4("4126dbc1-488e-4f6e-aadd-775dcbac482e", "UuidV4")]
#[case::uuid_v5("18cdf3d3-ea1b-5b23-a9c5-40abd0e2df22", "UuidV5")]
#[case::uuid_v6("1ea6ecef-eb9a-66fe-b62b-957b45f17e43", "UuidV6")]
#[case::ulid("01E4BYF64YZ97MDV6RH0HAMN6X", "Ulid")]
#[case::custom_uid("01FPT3YXZXJ1J437FES7CR5BCB", TEST_CUSTOM_UID)]
fn testDenormalize(normalizer: UidNormalizer, #[case] uuid_string: &str, #[case] uid_class: &str) {
    let expected = from_string(uid_class, uuid_string).unwrap();
    let actual = normalizer
        .denormalize(
            Value::from(uuid_string),
            &class(uid_class),
            None,
            &PhpArray::new(),
        )
        .unwrap();
    assert_equals(&expected, &actual);
}

/// The `\Error` of a denormalization.
fn php_error(normalizer: &UidNormalizer, ty: &str) -> php2rs_compatibility_tools::value::Thrown {
    let error = normalizer
        .denormalize(
            Value::from("1ea6ecef-eb9a-66fe-b62b-957b45f17e43"),
            ty,
            None,
            &PhpArray::new(),
        )
        .unwrap_err();
    match error.class {
        Class::Php(thrown) => *thrown,
        other => panic!("not a PHP error: {other:?}"),
    }
}

#[rstest]
fn testDenormalizeOurAbstractUid(normalizer: UidNormalizer) {
    let thrown = php_error(&normalizer, &class("AbstractUid"));
    assert_eq!(
        (thrown.class.as_str(), &*thrown.message.to_string_lossy()),
        (
            "Error",
            "Cannot call abstract method Symfony\\Component\\Uid\\AbstractUid::fromString()"
        )
    );
}

#[rstest]
fn testDenormalizeCustomAbstractUid(normalizer: UidNormalizer) {
    let thrown = php_error(&normalizer, TEST_ABSTRACT_CUSTOM_UID);
    assert_eq!(
        (thrown.class.as_str(), &*thrown.message.to_string_lossy()),
        (
            "Error",
            "Cannot instantiate abstract class Symfony\\Component\\Serializer\\Tests\\Normalizer\\TestAbstractCustomUid"
        )
    );
}

#[test]
fn testNormalizeWithNormalizationFormatPassedInConstructor() {
    let uid_normalizer = UidNormalizer::new(&context(Some("rfc4122")));
    let ulid = from_string("Ulid", "01ETWV01C0GYQ5N92ZK7QRGB10").unwrap();

    assert_eq!(
        uid_normalizer
            .normalize(&ulid, None, &PhpArray::new())
            .unwrap(),
        Value::from("0176b9b0-0580-87ae-5aa4-5f99ef882c20")
    );
    assert_eq!(
        uid_normalizer
            .normalize(&ulid, None, &context(Some("canonical")))
            .unwrap(),
        Value::from("01ETWV01C0GYQ5N92ZK7QRGB10")
    );
}

#[rstest]
fn testNormalizeWithNormalizationFormatNotValid(normalizer: UidNormalizer) {
    let error = normalizer
        .normalize(
            &UidObject::value(Uid::Ulid(Ulid::new(None).unwrap())),
            None,
            &context(Some("ccc")),
        )
        .unwrap_err();
    assert_eq!(
        (&error.class, error.message.as_str()),
        (&Class::Logic, "The \"ccc\" format is not valid.")
    );
}
