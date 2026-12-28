//! Port of Tests/TextSanitizer/StringSanitizerTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//! Generated from the upstream data providers (run with PHP 8.3).
//!
//! Upstream: symfony/html-sanitizer Tests/TextSanitizer/StringSanitizerTest.php

use php2rs_rustfony_html_sanitizer::text_sanitizer::string_sanitizer::{
    encode_html_entities, html_lower,
};
use rstest::rstest;

#[rstest]
#[case::exampleattr("exampleAttr", "exampleattr")]
#[case::row_2("aTTrΔ", "attrΔ")]
#[case::data_attr("data-attr", "data-attr")]
#[case::test_with_space("test with space", "test with space")]
fn testHtmlLower(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(expected, html_lower(input));
}

#[rstest]
#[case::empty_string("", "")]
#[case::row_2("\"", "&#34;")]
#[case::row_3("'", "&#039;")]
#[case::row_4("&", "&amp;")]
#[case::row_5("<", "&lt;")]
#[case::row_6(">", "&gt;")]
#[case::row_7("&lt;", "&amp;lt;")]
#[case::row_8("&gt;", "&amp;gt;")]
#[case::row_9("+", "&#43;")]
#[case::row_10("=", "&#61;")]
#[case::row_11("@", "&#64;")]
#[case::row_12("`", "&#96;")]
#[case::row_13("＜", "&#xFF1C;")]
#[case::row_14("＞", "&#xFF1E;")]
#[case::row_15("＋", "&#xFF0B;")]
#[case::row_16("＝", "&#xFF1D;")]
#[case::row_17("＠", "&#xFF20;")]
#[case::row_18("｀", "&#xFF40;")]
fn testEncodeHtmlEntites(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(expected, encode_html_entities(input.as_bytes()));
}
