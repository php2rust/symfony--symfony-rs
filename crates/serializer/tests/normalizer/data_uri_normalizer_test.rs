//! DataUriNormalizerTest.php at symfony/serializer: the tests that need
//! no `\SplFileObject` or http-foundation `File` object (PHP's file
//! classes are not run-time classes of this port yet).
//!
//! Upstream: symfony/serializer Tests/Normalizer/DataUriNormalizerTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_serializer::SerializerComponent;
use symfony_serializer::normalizer::{DataUriNormalizer, DenormalizerInterface};

const TEST_GIF_DATA: &str =
    "data:image/gif;base64,R0lGODdhAQABAIAAAP///////ywAAAAAAQABAAACAkQBADs=";
const TEST_TXT_DATA: &str = "data:text/plain,K%C3%A9vin%20Dunglas%0A";

const UNEXPECTED_VALUE: &str =
    "Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException";
const NOT_NORMALIZABLE: &str =
    "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException";

fn normalizer() -> DataUriNormalizer {
    DataUriNormalizer::default()
}

fn supports(data: &str, ty: &str) -> bool {
    normalizer()
        .supports_denormalization(&Value::from(data), ty, None, &PhpArray::new())
        .unwrap()
}

#[test]
fn testInterface() {
    let normalizer = normalizer();
    assert!(normalizer.as_normalizer().is_some());
    assert!(normalizer.as_denormalizer().is_some());
}

#[test]
fn testSupportsDenormalization() {
    assert!(!supports("foo", "Bar"));
    assert!(supports(TEST_GIF_DATA, "SplFileInfo"));
    assert!(supports(TEST_GIF_DATA, "SplFileObject"));
    assert!(supports(
        TEST_TXT_DATA,
        "Symfony\\Component\\HttpFoundation\\File\\File"
    ));
}

#[test]
fn testGiveNotAccessToLocalFiles() {
    let e = normalizer()
        .denormalize(
            Value::from("/etc/shadow"),
            "SplFileObject",
            None,
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(e.is_a(UNEXPECTED_VALUE));
    assert_eq!("The provided \"data:\" URI is not valid.", e.get_message());
}

#[test]
fn testDenormalizeArray() {
    let e = normalizer()
        .denormalize(
            Value::Array(php_array!["path" => "/etc/shadow"]),
            "Symfony\\Component\\HttpFoundation\\File\\File",
            None,
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(e.is_a(NOT_NORMALIZABLE));
    assert_eq!("The provided \"data:\" URI is not valid.", e.get_message());
}

/// `invalidUriProvider()`.
const INVALID_URIS: [Option<&str>; 12] = [
    Some("dataxbase64"),
    Some("data:HelloWorld"),
    Some("data:text/html;charset=,%3Ch1%3EHello!%3C%2Fh1%3E"),
    Some("data:text/html;charset,%3Ch1%3EHello!%3C%2Fh1%3E"),
    Some(
        "data:base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQAQMAAAAlPW0iAAAABlBMVEUAAAD///+l2Z/dAAAAM0lEQVR4nGP4/5/h/1+G/58ZDrAz3D/McH8yw83NDDeNGe4Ug9C9zwz3gVLMDA/A6P9/AFGGFyjOXZtQAAAAAElFTkSuQmCC",
    ),
    Some(""),
    None,
    Some("http://wikipedia.org"),
    Some("base64"),
    Some(
        "iVBORw0KGgoAAAANSUhEUgAAABAAAAAQAQMAAAAlPW0iAAAABlBMVEUAAAD///+l2Z/dAAAAM0lEQVR4nGP4/5/h/1+G/58ZDrAz3D/McH8yw83NDDeNGe4Ug9C9zwz3gVLMDA/A6P9/AFGGFyjOXZtQAAAAAElFTkSuQmCC",
    ),
    Some(
        " data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAgAAAAIBAMAAAA2IaO4AAAAFVBMVEXk5OTn5+ft7e319fX29vb5+fn///++GUmVAAAALUlEQVQIHWNICnYLZnALTgpmMGYIFWYIZTA2ZFAzTTFlSDFVMwVyQhmAwsYMAKDaBy0axX/iAAAAAElFTkSuQmCC",
    ),
    Some(
        "   data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAgAAAAIBAMAAAA2IaO4AAAAFVBMVEXk5OTn5+ft7e319fX29vb5+fn///++GUmVAAAALUlEQVQIHWNICnYLZnALTgpmMGYIFWYIZTA2ZFAzTTFlSDFVMwVyQhmAwsYMAKDaBy0axX/iAAAAAElFTkSuQmCC",
    ),
];

#[test]
fn testInvalidData() {
    for uri in INVALID_URIS {
        let data = uri.map_or(Value::Null, Value::from);
        let e = normalizer()
            .denormalize(data, "SplFileObject", None, &PhpArray::new())
            .map(|_| ())
            .unwrap_err();
        assert!(e.is_a(UNEXPECTED_VALUE), "{uri:?}");
    }
}
