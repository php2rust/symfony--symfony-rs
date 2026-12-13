//! Port of Symfony\Component\Translation\Tests\Dumper\QtFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/QtFileDumperTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_translation::MessageCatalogue;
use symfony_translation::dumper::QtFileDumper;

use super::{assert_equals_fixture, format};
use crate::common::messages;

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

#[test]
fn testFormatCatalogue() {
    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    catalogue.add(
        &messages(&[("foo", "bar"), ("foo_bar", "foobar"), ("bar_foo", "barfoo")]),
        b"resources",
    );
    catalogue.set_metadata(
        b"foo_bar",
        Value::Array(php_array![
            "comments" => list(&["Comment 1", "Comment 2"]),
            "flags" => list(&["fuzzy", "another"]),
            "sources" => list(&["src/file_1", "src/file_2:50"]),
        ]),
        b"resources",
    );
    catalogue.set_metadata(
        b"bar_foo",
        Value::Array(php_array![
            "comments" => "Comment",
            "flags" => "fuzzy",
            "sources" => "src/file_1",
        ]),
        b"resources",
    );

    let dumper = QtFileDumper::new();

    assert_equals_fixture(
        "resources.ts",
        &format(&dumper, &catalogue, "resources", &PhpArray::new()),
    );
}
