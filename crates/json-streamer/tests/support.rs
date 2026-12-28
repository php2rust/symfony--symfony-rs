//! Helpers the ported tests share.
//!
//! Upstream: none

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::Error;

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
    php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new())
}

/// An internal `\Traversable` (`\ArrayObject`, `\ArrayIterator`, a
/// `\Generator`): its class and the entries `foreach` gives.
#[derive(Debug)]
pub struct Traversable {
    class: &'static str,
    entries: Vec<(Value, Value)>,
}

impl Traversable {
    /// `new $class($array)`.
    pub fn value(class: &'static str, array: &PhpArray) -> Value {
        let entries = array
            .iter()
            .map(|(key, value)| {
                let key = match key {
                    php2rs_compatibility_tools::value::Key::Int(i) => Value::Int(*i),
                    php2rs_compatibility_tools::value::Key::Str(s) => Value::String(s.clone()),
                };
                (key, value.clone())
            })
            .collect();
        Value::new_object(Self { class, entries })
    }

    /// A `\Generator` that yields `values` (keys 0, 1, ...).
    pub fn generator(values: &[Value]) -> Value {
        Self::value("Generator", &PhpArray::list(values.iter().cloned()))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for Traversable {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let interfaces: &[&str] = match self.class {
            "ArrayObject" => &[
                "ArrayObject",
                "IteratorAggregate",
                "ArrayAccess",
                "Countable",
            ],
            "ArrayIterator" => &[
                "ArrayIterator",
                "SeekableIterator",
                "Iterator",
                "ArrayAccess",
                "Countable",
            ],
            _ => &["Generator", "Iterator"],
        };
        class.eq_ignore_ascii_case("Traversable")
            || interfaces.iter().any(|i| i.eq_ignore_ascii_case(class))
    }

    fn traverse(
        &self,
    ) -> Option<Result<Vec<(Value, Value)>, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(self.entries.clone()))
    }
}
