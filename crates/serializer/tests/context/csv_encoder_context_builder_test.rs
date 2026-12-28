//! CsvEncoderContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Encoder/CsvEncoderContextBuilderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::encoder::CsvEncoderContextBuilder;
use php2rs_rustfony_serializer::encoder::csv_encoder::{
    AS_COLLECTION_KEY, DELIMITER_KEY, ENCLOSURE_KEY, END_OF_LINE, ESCAPE_FORMULAS_KEY, HEADERS_KEY,
    KEY_SEPARATOR_KEY, NO_HEADERS_KEY, OUTPUT_UTF8_BOM_KEY,
};
use rstest::rstest;

use crate::normalizer::support::expect_error;

/// The context of `withersDataProvider()` with null values.
fn null_values() -> PhpArray {
    php_array![
        DELIMITER_KEY => Value::Null,
        ENCLOSURE_KEY => Value::Null,
        KEY_SEPARATOR_KEY => Value::Null,
        HEADERS_KEY => Value::Null,
        ESCAPE_FORMULAS_KEY => Value::Null,
        AS_COLLECTION_KEY => Value::Null,
        NO_HEADERS_KEY => Value::Null,
        END_OF_LINE => Value::Null,
        OUTPUT_UTF8_BOM_KEY => Value::Null,
    ]
}

/// The calls of `testWithers()`, each with its value or with `null`.
fn with_all(with_values: bool) -> PhpArray {
    let v = |value| with_values.then_some(value);
    CsvEncoderContextBuilder::new()
        .with_delimiter(v(";"))
        .unwrap()
        .with_enclosure(v("\""))
        .unwrap()
        .with_key_separator(v("_"))
        .with_headers(with_values.then(|| php_array!["h1", "h2"]))
        .with_escaped_formulas(with_values.then_some(true))
        .with_as_collection(with_values.then_some(true))
        .with_no_headers(with_values.then_some(false))
        .with_end_of_line(v("EOL"))
        .with_output_utf8_bom(with_values.then_some(false))
        .to_array()
}

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(true)]
#[case::with_null_values(false)]
fn testWithers(#[case] with_values: bool) {
    let values = if with_values {
        php_array![
            DELIMITER_KEY => ";",
            ENCLOSURE_KEY => "\"",
            KEY_SEPARATOR_KEY => "_",
            HEADERS_KEY => php_array!["h1", "h2"],
            ESCAPE_FORMULAS_KEY => true,
            AS_COLLECTION_KEY => true,
            NO_HEADERS_KEY => false,
            END_OF_LINE => "EOL",
            OUTPUT_UTF8_BOM_KEY => false,
        ]
    } else {
        null_values()
    };
    assert_eq!(values, with_all(with_values));
}

#[test]
fn testWithersWithoutValue() {
    let context = CsvEncoderContextBuilder::new()
        .with_delimiter(None)
        .unwrap()
        .with_enclosure(None)
        .unwrap()
        .with_key_separator(None)
        .with_headers(None)
        .with_escaped_formulas(None)
        .with_as_collection(None)
        .with_no_headers(None)
        .with_end_of_line(None)
        .with_output_utf8_bom(None)
        .to_array();
    assert_eq!(null_values(), context);
}

#[test]
fn testCannotSetMultipleBytesAsDelimiter() {
    expect_error(
        CsvEncoderContextBuilder::new().with_delimiter(Some("ọ")),
        "InvalidArgumentException",
        None,
    );
}

#[test]
fn testCannotSetMultipleBytesAsEnclosure() {
    expect_error(
        CsvEncoderContextBuilder::new().with_enclosure(Some("ọ")),
        "InvalidArgumentException",
        None,
    );
}
