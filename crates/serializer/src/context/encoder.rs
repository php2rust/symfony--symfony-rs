//! Port of the encoder context builders of
//! Symfony\Component\Serializer\Context\Encoder.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Context/Encoder/CsvEncoderContextBuilder.php Context/Encoder/JsonEncoderContextBuilder.php Context/Encoder/XmlEncoderContextBuilder.php Context/Encoder/YamlEncoderContextBuilder.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{ContextBuilderTrait, context_builder, nullable};
use crate::encoder::csv_encoder::{
    AS_COLLECTION_KEY, DELIMITER_KEY, ENCLOSURE_KEY, END_OF_LINE, ESCAPE_FORMULAS_KEY, HEADERS_KEY,
    KEY_SEPARATOR_KEY, NO_HEADERS_KEY, OUTPUT_UTF8_BOM_KEY,
};
use crate::encoder::{JsonDecode, JsonEncode, xml_encoder};
use crate::{Error, Result};

context_builder!(
    /// `CsvEncoderContextBuilder`.
    CsvEncoderContextBuilder
);

/// The checks of `withDelimiter()` and `withEnclosure()`: a single byte.
fn single_character(value: Option<&str>, what: &str) -> Result<Value> {
    match value {
        None => Ok(Value::Null),
        Some(value) if value.len() == 1 => Ok(Value::from(value)),
        Some(value) => Err(Error::invalid_argument(format!(
            "The \"{value}\" {what} must be a single character."
        ))),
    }
}

impl CsvEncoderContextBuilder {
    /// `withDelimiter($delimiter)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a delimiter of more than one byte.
    pub fn with_delimiter(self, delimiter: Option<&str>) -> Result<Self> {
        let delimiter = single_character(delimiter, "delimiter")?;
        Ok(self.with(DELIMITER_KEY, delimiter))
    }

    /// `withEnclosure($enclosure)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an enclosure of more than one byte.
    pub fn with_enclosure(self, enclosure: Option<&str>) -> Result<Self> {
        let enclosure = single_character(enclosure, "enclosure")?;
        Ok(self.with(ENCLOSURE_KEY, enclosure))
    }

    /// `withKeySeparator($keySeparator)`.
    #[must_use]
    pub fn with_key_separator(self, key_separator: Option<&str>) -> Self {
        self.with(KEY_SEPARATOR_KEY, nullable(key_separator))
    }

    /// `withHeaders($headers)`.
    #[must_use]
    pub fn with_headers(self, headers: Option<PhpArray>) -> Self {
        self.with(HEADERS_KEY, nullable(headers))
    }

    /// `withEscapedFormulas($escapedFormulas)`.
    #[must_use]
    pub fn with_escaped_formulas(self, escaped_formulas: Option<bool>) -> Self {
        self.with(ESCAPE_FORMULAS_KEY, nullable(escaped_formulas))
    }

    /// `withAsCollection($asCollection)`.
    #[must_use]
    pub fn with_as_collection(self, as_collection: Option<bool>) -> Self {
        self.with(AS_COLLECTION_KEY, nullable(as_collection))
    }

    /// `withNoHeaders($noHeaders)`.
    #[must_use]
    pub fn with_no_headers(self, no_headers: Option<bool>) -> Self {
        self.with(NO_HEADERS_KEY, nullable(no_headers))
    }

    /// `withEndOfLine($endOfLine)`.
    #[must_use]
    pub fn with_end_of_line(self, end_of_line: Option<&str>) -> Self {
        self.with(END_OF_LINE, nullable(end_of_line))
    }

    /// `withOutputUtf8Bom($outputUtf8Bom)`.
    #[must_use]
    pub fn with_output_utf8_bom(self, output_utf8_bom: Option<bool>) -> Self {
        self.with(OUTPUT_UTF8_BOM_KEY, nullable(output_utf8_bom))
    }
}

context_builder!(
    /// `JsonEncoderContextBuilder`.
    JsonEncoderContextBuilder
);

impl JsonEncoderContextBuilder {
    /// `withEncodeOptions($options)`.
    #[must_use]
    pub fn with_encode_options(self, options: Option<i64>) -> Self {
        self.with(JsonEncode::OPTIONS, nullable(options))
    }

    /// `withDecodeOptions($options)`.
    #[must_use]
    pub fn with_decode_options(self, options: Option<i64>) -> Self {
        self.with(JsonDecode::OPTIONS, nullable(options))
    }

    /// `withAssociative($associative)`.
    #[must_use]
    pub fn with_associative(self, associative: Option<bool>) -> Self {
        self.with(JsonDecode::ASSOCIATIVE, nullable(associative))
    }

    /// `withRecursionDepth($recursionDepth)`.
    #[must_use]
    pub fn with_recursion_depth(self, recursion_depth: Option<i64>) -> Self {
        self.with(JsonDecode::RECURSION_DEPTH, nullable(recursion_depth))
    }
}

context_builder!(
    /// `XmlEncoderContextBuilder`.
    XmlEncoderContextBuilder
);

impl XmlEncoderContextBuilder {
    /// `withAsCollection($asCollection)`.
    #[must_use]
    pub fn with_as_collection(self, as_collection: Option<bool>) -> Self {
        self.with(xml_encoder::AS_COLLECTION, nullable(as_collection))
    }

    /// `withDecoderIgnoredNodeTypes($decoderIgnoredNodeTypes)`.
    #[must_use]
    pub fn with_decoder_ignored_node_types(self, types: Option<PhpArray>) -> Self {
        self.with(xml_encoder::DECODER_IGNORED_NODE_TYPES, nullable(types))
    }

    /// `withEncoderIgnoredNodeTypes($encoderIgnoredNodeTypes)`.
    #[must_use]
    pub fn with_encoder_ignored_node_types(self, types: Option<PhpArray>) -> Self {
        self.with(xml_encoder::ENCODER_IGNORED_NODE_TYPES, nullable(types))
    }

    /// `withEncoding($encoding)`.
    #[must_use]
    pub fn with_encoding(self, encoding: Option<&str>) -> Self {
        self.with(xml_encoder::ENCODING, nullable(encoding))
    }

    /// `withFormatOutput($formatOutput)`.
    #[must_use]
    pub fn with_format_output(self, format_output: Option<bool>) -> Self {
        self.with(xml_encoder::FORMAT_OUTPUT, nullable(format_output))
    }

    /// `withLoadOptions($loadOptions)`.
    #[must_use]
    pub fn with_load_options(self, load_options: Option<i64>) -> Self {
        self.with(xml_encoder::LOAD_OPTIONS, nullable(load_options))
    }

    /// `withSaveOptions($saveOptions)`.
    #[must_use]
    pub fn with_save_options(self, save_options: Option<i64>) -> Self {
        self.with(xml_encoder::SAVE_OPTIONS, nullable(save_options))
    }

    /// `withRemoveEmptyTags($removeEmptyTags)`.
    #[must_use]
    pub fn with_remove_empty_tags(self, remove_empty_tags: Option<bool>) -> Self {
        self.with(xml_encoder::REMOVE_EMPTY_TAGS, nullable(remove_empty_tags))
    }

    /// `withRootNodeName($rootNodeName)`.
    #[must_use]
    pub fn with_root_node_name(self, root_node_name: Option<&str>) -> Self {
        self.with(xml_encoder::ROOT_NODE_NAME, nullable(root_node_name))
    }

    /// `withStandalone($standalone)`.
    #[must_use]
    pub fn with_standalone(self, standalone: Option<bool>) -> Self {
        self.with(xml_encoder::STANDALONE, nullable(standalone))
    }

    /// `withTypeCastAttributes($typeCastAttributes)`.
    #[must_use]
    pub fn with_type_cast_attributes(self, type_cast_attributes: Option<bool>) -> Self {
        self.with(
            xml_encoder::TYPE_CAST_ATTRIBUTES,
            nullable(type_cast_attributes),
        )
    }

    /// `withVersion($version)`.
    #[must_use]
    pub fn with_version(self, version: Option<&str>) -> Self {
        self.with(xml_encoder::VERSION, nullable(version))
    }

    /// `withCdataWrapping($cdataWrapping)`.
    #[must_use]
    pub fn with_cdata_wrapping(self, cdata_wrapping: Option<bool>) -> Self {
        self.with(xml_encoder::CDATA_WRAPPING, nullable(cdata_wrapping))
    }

    /// `withCdataWrappingPattern($cdataWrappingPattern)`.
    #[must_use]
    pub fn with_cdata_wrapping_pattern(self, cdata_wrapping_pattern: Option<&str>) -> Self {
        self.with(
            xml_encoder::CDATA_WRAPPING_PATTERN,
            nullable(cdata_wrapping_pattern),
        )
    }

    /// `withIgnoreEmptyAttributes($ignoreEmptyAttributes)`.
    #[must_use]
    pub fn with_ignore_empty_attributes(self, ignore_empty_attributes: Option<bool>) -> Self {
        self.with(
            xml_encoder::IGNORE_EMPTY_ATTRIBUTES,
            nullable(ignore_empty_attributes),
        )
    }

    /// `withPreserveNumericKeys($preserveNumericKeys)`.
    #[must_use]
    pub fn with_preserve_numeric_keys(self, preserve_numeric_keys: Option<bool>) -> Self {
        self.with(
            xml_encoder::PRESERVE_NUMERIC_KEYS,
            nullable(preserve_numeric_keys),
        )
    }

    /// `withBooleanRepr($booleanRepr)`: the strings that represent true
    /// and false when encoding, for example `['true', 'false']` or
    /// `['yes', 'no']`.
    #[must_use]
    pub fn with_boolean_repr(self, boolean_repr: Option<PhpArray>) -> Self {
        self.with(xml_encoder::BOOLEAN_REPR, nullable(boolean_repr))
    }

    /// `withForceCollection($forceCollection)`: the tags that must always
    /// be decoded as a collection, even when there is only one occurrence.
    #[must_use]
    pub fn with_force_collection(self, force_collection: Option<PhpArray>) -> Self {
        self.with(xml_encoder::FORCE_COLLECTION, nullable(force_collection))
    }
}

#[cfg(feature = "yaml")]
context_builder!(
    /// `YamlEncoderContextBuilder`.
    YamlEncoderContextBuilder
);

#[cfg(feature = "yaml")]
impl YamlEncoderContextBuilder {
    /// `withInlineThreshold($inlineThreshold)`.
    #[must_use]
    pub fn with_inline_threshold(self, inline_threshold: Option<i64>) -> Self {
        use crate::encoder::yaml_encoder::YAML_INLINE;
        self.with(YAML_INLINE, nullable(inline_threshold))
    }

    /// `withIndentLevel($indentLevel)`.
    #[must_use]
    pub fn with_indent_level(self, indent_level: Option<i64>) -> Self {
        use crate::encoder::yaml_encoder::YAML_INDENT;
        self.with(YAML_INDENT, nullable(indent_level))
    }

    /// `withFlags($flags)`.
    #[must_use]
    pub fn with_flags(self, flags: Option<i64>) -> Self {
        use crate::encoder::yaml_encoder::YAML_FLAGS;
        self.with(YAML_FLAGS, nullable(flags))
    }

    /// `withPreservedEmptyObjects($preserveEmptyObjects)`.
    #[must_use]
    pub fn with_preserved_empty_objects(self, preserve_empty_objects: Option<bool>) -> Self {
        use crate::encoder::yaml_encoder::PRESERVE_EMPTY_OBJECTS;
        self.with(PRESERVE_EMPTY_OBJECTS, nullable(preserve_empty_objects))
    }
}
