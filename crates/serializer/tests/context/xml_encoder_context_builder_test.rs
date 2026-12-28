//! XmlEncoderContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Encoder/XmlEncoderContextBuilderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::encoder::XmlEncoderContextBuilder;
use php2rs_rustfony_serializer::encoder::xml_encoder::{
    AS_COLLECTION, BOOLEAN_REPR, CDATA_WRAPPING, CDATA_WRAPPING_PATTERN,
    DECODER_IGNORED_NODE_TYPES, ENCODER_IGNORED_NODE_TYPES, ENCODING, FORCE_COLLECTION,
    FORMAT_OUTPUT, IGNORE_EMPTY_ATTRIBUTES, LOAD_OPTIONS, REMOVE_EMPTY_TAGS, ROOT_NODE_NAME,
    SAVE_OPTIONS, STANDALONE, TYPE_CAST_ATTRIBUTES, VERSION,
};
use rstest::rstest;

/// `\XML_TEXT_NODE`.
const XML_TEXT_NODE: i64 = 3;
/// `\XML_PI_NODE`.
const XML_PI_NODE: i64 = 7;
/// `\XML_COMMENT_NODE`.
const XML_COMMENT_NODE: i64 = 8;
/// `\LIBXML_COMPACT`.
const LIBXML_COMPACT: i64 = 65536;
/// `\LIBXML_NOERROR`.
const LIBXML_NOERROR: i64 = 32;

const CDATA_PATTERN: &str = "/[<>&\"']/";

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(true)]
#[case::with_null_values(false)]
fn testWithers(#[case] with_values: bool) {
    let values = if with_values {
        php_array![
            AS_COLLECTION => true,
            DECODER_IGNORED_NODE_TYPES => php_array![XML_PI_NODE, XML_COMMENT_NODE],
            ENCODER_IGNORED_NODE_TYPES => php_array![XML_TEXT_NODE],
            ENCODING => "UTF-8",
            FORCE_COLLECTION => php_array!["order"],
            FORMAT_OUTPUT => false,
            LOAD_OPTIONS => LIBXML_COMPACT,
            SAVE_OPTIONS => LIBXML_NOERROR,
            REMOVE_EMPTY_TAGS => true,
            ROOT_NODE_NAME => "root",
            STANDALONE => false,
            TYPE_CAST_ATTRIBUTES => true,
            VERSION => "1.0",
            CDATA_WRAPPING => false,
            CDATA_WRAPPING_PATTERN => CDATA_PATTERN,
            IGNORE_EMPTY_ATTRIBUTES => true,
            BOOLEAN_REPR => php_array!["true", "false"],
        ]
    } else {
        let mut values = PhpArray::new();
        for key in [
            AS_COLLECTION,
            DECODER_IGNORED_NODE_TYPES,
            ENCODER_IGNORED_NODE_TYPES,
            ENCODING,
            FORCE_COLLECTION,
            FORMAT_OUTPUT,
            LOAD_OPTIONS,
            SAVE_OPTIONS,
            REMOVE_EMPTY_TAGS,
            ROOT_NODE_NAME,
            STANDALONE,
            TYPE_CAST_ATTRIBUTES,
            VERSION,
            CDATA_WRAPPING,
            CDATA_WRAPPING_PATTERN,
            IGNORE_EMPTY_ATTRIBUTES,
            BOOLEAN_REPR,
        ] {
            values.insert(key, Value::Null);
        }
        values
    };
    let some = |value| with_values.then_some(value);
    let context = XmlEncoderContextBuilder::new()
        .with_as_collection(some(true))
        .with_decoder_ignored_node_types(
            with_values.then(|| php_array![XML_PI_NODE, XML_COMMENT_NODE]),
        )
        .with_encoder_ignored_node_types(with_values.then(|| php_array![XML_TEXT_NODE]))
        .with_encoding(with_values.then_some("UTF-8"))
        .with_force_collection(with_values.then(|| php_array!["order"]))
        .with_format_output(some(false))
        .with_load_options(with_values.then_some(LIBXML_COMPACT))
        .with_save_options(with_values.then_some(LIBXML_NOERROR))
        .with_remove_empty_tags(some(true))
        .with_root_node_name(with_values.then_some("root"))
        .with_standalone(some(false))
        .with_type_cast_attributes(some(true))
        .with_version(with_values.then_some("1.0"))
        .with_cdata_wrapping(some(false))
        .with_cdata_wrapping_pattern(with_values.then_some(CDATA_PATTERN))
        .with_ignore_empty_attributes(some(true))
        .with_boolean_repr(with_values.then(|| php_array!["true", "false"]))
        .to_array();
    assert_eq!(values, context);
}
