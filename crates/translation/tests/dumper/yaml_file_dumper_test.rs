//! Port of Symfony\Component\Translation\Tests\Dumper\YamlFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/YamlFileDumperTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_translation::dumper::YamlFileDumper;

use super::{assert_equals_fixture, catalogue_with, format};

#[test]
fn testTreeFormatCatalogue() {
    let catalogue = catalogue_with("en", &[("foo.bar1", "value1"), ("foo.bar2", "value2")]);

    let dumper = YamlFileDumper::default();

    assert_equals_fixture(
        "messages.yml",
        &format(
            &dumper,
            &catalogue,
            "messages",
            &php_array!["as_tree" => true, "inline" => 999_i64],
        ),
    );
}

#[test]
fn testLinearFormatCatalogue() {
    let catalogue = catalogue_with("en", &[("foo.bar1", "value1"), ("foo.bar2", "value2")]);

    let dumper = YamlFileDumper::default();

    assert_equals_fixture(
        "messages_linear.yml",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}
