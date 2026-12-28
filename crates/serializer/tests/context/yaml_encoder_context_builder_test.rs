//! YamlEncoderContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Encoder/YamlEncoderContextBuilderTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::encoder::YamlEncoderContextBuilder;
use php2rs_rustfony_serializer::encoder::yaml_encoder::{
    PRESERVE_EMPTY_OBJECTS, YAML_FLAGS, YAML_INDENT, YAML_INLINE,
};
use rstest::rstest;

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(Some(4), Some(16), Some(128), Some(false))]
#[case::with_null_values(None, None, None, None)]
fn testWithers(
    #[case] indent: Option<i64>,
    #[case] inline: Option<i64>,
    #[case] flags: Option<i64>,
    #[case] preserve_empty_objects: Option<bool>,
) {
    let int = |v: Option<i64>| v.map_or(Value::Null, Value::Int);
    let values = php_array![
        YAML_INDENT => int(indent),
        YAML_INLINE => int(inline),
        YAML_FLAGS => int(flags),
        PRESERVE_EMPTY_OBJECTS => preserve_empty_objects.map_or(Value::Null, Value::Bool),
    ];
    let context = YamlEncoderContextBuilder::new()
        .with_indent_level(indent)
        .with_inline_threshold(inline)
        .with_flags(flags)
        .with_preserved_empty_objects(preserve_empty_objects)
        .to_array();
    assert_eq!(values, context);
}
