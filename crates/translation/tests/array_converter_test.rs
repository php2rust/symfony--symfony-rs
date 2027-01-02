//! Port of Symfony\Component\Translation\Tests\Util\ArrayConverterTest.php.
//! Names and assertions are PHPUnit's; the provider's cases are rstest
//! cases.
//!
//! Upstream: symfony/translation Tests/Util/ArrayConverterTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_translation::util::ArrayConverter;
use rstest::rstest;

#[rstest]
#[case::consecutive_dots(
    php_array!["a..b" => "first", "a.b" => "second", "more...dots" => "third"],
    php_array!["a..b" => "first", "a" => php_array!["b" => "second"], "more...dots" => "third"],
)]
#[case::nested(
    php_array!["foo1" => "bar", "foo.bar" => "value"],
    php_array!["foo1" => "bar", "foo" => php_array!["bar" => "value"]],
)]
#[case::message_and_subtree(
    php_array!["foo.bar" => "value1", "foo.bar.test" => "value2"],
    php_array!["foo" => php_array!["bar" => "value1", "bar.test" => "value2"]],
)]
#[case::subtree_then_message(
    php_array![
        "foo.level2.level3.level4" => "value1",
        "foo.level2" => "value2",
        "foo.bar" => "value3",
    ],
    php_array!["foo" => php_array![
        "level2" => "value2",
        "level2.level3.level4" => "value1",
        "bar" => "value3",
    ]],
)]
#[case::dots_at_the_ends(
    php_array![
        "foo." => "foo.",
        ".bar" => ".bar",
        "abc.abc" => "value",
        "bcd.bcd." => "value",
        ".cde.cde." => "value",
        ".def.def" => "value",
    ],
    php_array![
        "foo." => "foo.",
        ".bar" => ".bar",
        "abc" => php_array!["abc" => "value"],
        "bcd" => php_array!["bcd." => "value"],
        ".cde" => php_array!["cde." => "value"],
        ".def" => php_array!["def" => "value"],
    ],
)]
fn testDump(#[case] input: PhpArray, #[case] expected_output: PhpArray) {
    assert_eq!(expected_output, ArrayConverter::expand_to_tree(&input));
}
