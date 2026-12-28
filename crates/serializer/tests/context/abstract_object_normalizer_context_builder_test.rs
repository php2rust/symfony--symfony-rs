//! AbstractObjectNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/AbstractObjectNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::context::normalizer::{
    AbstractNormalizerContextBuilder, AbstractObjectNormalizerContextBuilder,
};
use php2rs_rustfony_serializer::context::{ContextBuilderInterface, ContextBuilderTrait};
use php2rs_rustfony_serializer::normalizer::abstract_object_normalizer::{
    DEEP_OBJECT_TO_POPULATE, DEPTH_KEY_PATTERN, DISABLE_TYPE_ENFORCEMENT, ENABLE_MAX_DEPTH,
    ENABLE_TYPE_CONVERSION, EXCLUDE_FROM_CACHE_KEY, MAX_DEPTH_HANDLER, PRESERVE_EMPTY_OBJECTS,
    SKIP_NULL_VALUES, SKIP_UNINITIALIZED_VALUES,
};
use php2rs_rustfony_serializer::php::Callback;
use rstest::rstest;

/// `new class extends AbstractObjectNormalizerContextBuilder {}`.
#[derive(Debug, Default)]
struct ContextBuilder {
    context: PhpArray,
}

impl ContextBuilderTrait for ContextBuilder {
    fn context(&self) -> &PhpArray {
        &self.context
    }

    fn from_context(context: PhpArray) -> Self {
        Self { context }
    }
}

impl AbstractNormalizerContextBuilder for ContextBuilder {}
impl AbstractObjectNormalizerContextBuilder for ContextBuilder {}

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(true)]
#[case::with_null_values(false)]
fn testWithers(#[case] with_values: bool) {
    let handler = Value::new_object(Callback::new(|_| Ok(Value::Null)));
    let values = if with_values {
        php_array![
            ENABLE_MAX_DEPTH => true,
            DEPTH_KEY_PATTERN => "%s_%s",
            DISABLE_TYPE_ENFORCEMENT => false,
            ENABLE_TYPE_CONVERSION => false,
            SKIP_NULL_VALUES => true,
            SKIP_UNINITIALIZED_VALUES => false,
            MAX_DEPTH_HANDLER => handler.clone(),
            EXCLUDE_FROM_CACHE_KEY => php_array!["key"],
            DEEP_OBJECT_TO_POPULATE => true,
            PRESERVE_EMPTY_OBJECTS => false,
        ]
    } else {
        let mut values = PhpArray::new();
        for key in [
            ENABLE_MAX_DEPTH,
            DEPTH_KEY_PATTERN,
            DISABLE_TYPE_ENFORCEMENT,
            ENABLE_TYPE_CONVERSION,
            SKIP_NULL_VALUES,
            SKIP_UNINITIALIZED_VALUES,
            MAX_DEPTH_HANDLER,
            EXCLUDE_FROM_CACHE_KEY,
            DEEP_OBJECT_TO_POPULATE,
            PRESERVE_EMPTY_OBJECTS,
        ] {
            values.insert(key, Value::Null);
        }
        values
    };
    let some = |value: bool| with_values.then_some(value);
    let context = ContextBuilder::default()
        .with_enable_max_depth(some(true))
        .with_depth_key_pattern(with_values.then_some("%s_%s"))
        .unwrap()
        .with_disable_type_enforcement(some(false))
        .with_enable_type_conversion(some(false))
        .with_skip_null_values(some(true))
        .with_skip_uninitialized_values(some(false))
        .with_max_depth_handler(with_values.then_some(handler))
        .with_exclude_from_cache_keys(with_values.then(|| php_array!["key"]))
        .with_deep_object_to_populate(some(true))
        .with_preserve_empty_objects(some(false))
        .to_array();
    assert_eq!(values, context);
}

/// `validateDepthKeyPatternDataProvider()`.
#[rstest]
#[case("depth_%s::%s", false)]
#[case("%%%s %%s %%%%%s", false)]
#[case("%s%%%s", false)]
#[case("", true)]
#[case("depth_%d::%s", true)]
#[case("%s_%s::%s", true)]
fn testValidateDepthKeyPattern(#[case] pattern: &str, #[case] expect_exception: bool) {
    let exception = ContextBuilder::default()
        .with_depth_key_pattern(Some(pattern))
        .err();
    if let Some(exception) = &exception {
        assert!(
            exception.is_a("Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException")
        );
    }
    assert_eq!(expect_exception, exception.is_some());
}
