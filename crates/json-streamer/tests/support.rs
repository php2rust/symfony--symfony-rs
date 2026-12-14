//! Helpers the ported tests share.
//!
//! Upstream: none

use php_date::object::date_of;
use php_date::{DateTimeImmutable, DateTimeZone};
use php_value::{PhpArray, Value};
use symfony_json_streamer::Error;

/// `Symfony\Component\JsonStreamer\Exception\InvalidArgumentException`.
pub const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\InvalidArgumentException";

/// `new \DateTimeImmutable($text, $zone)`.
pub fn date(text: &str, zone: Option<&str>) -> DateTimeImmutable {
    let zone = zone.map(|z| DateTimeZone::new(z).unwrap());
    DateTimeImmutable::new(text, zone.as_ref()).unwrap()
}

/// `new \DateTimeZone($name)` as a PHP value.
pub fn zone(name: &str) -> Value {
    Value::new_object(DateTimeZone::new(name).unwrap())
}

/// `$this->assertEquals($expected, $actual)` of two dates: PHPUnit's
/// `DateTimeComparator` compares the instants.
pub fn assert_date_equals(expected: &DateTimeImmutable, actual: &Value) {
    let actual = date_of(actual).expect("a date");
    assert_eq!(expected.format("U.u"), actual.format("U.u"));
}

/// `expectException(InvalidArgumentException::class)` and its message.
pub fn assert_invalid_argument(error: &Error, message: &str) {
    assert!(error.is_a(INVALID_ARGUMENT), "{error}");
    assert!(error.message().contains(message), "{error}");
}

/// `[$key => $value, ...]`.
pub fn options(entries: &[(&str, Value)]) -> PhpArray {
    let mut options = PhpArray::new();
    for (key, value) in entries {
        options.insert(*key, value.clone());
    }
    options
}

/// `new \stdClass()`.
pub fn std_class() -> Value {
    php_value::object::StdClass::object(PhpArray::new())
}
