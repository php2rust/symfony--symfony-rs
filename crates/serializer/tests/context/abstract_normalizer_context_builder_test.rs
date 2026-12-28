//! AbstractNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/AbstractNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::context::normalizer::AbstractNormalizerContextBuilder;
use php2rs_rustfony_serializer::context::{ContextBuilderInterface, ContextBuilderTrait};
use php2rs_rustfony_serializer::normalizer::abstract_normalizer::{
    ALLOW_EXTRA_ATTRIBUTES, ATTRIBUTES, CALLBACKS, CIRCULAR_REFERENCE_HANDLER,
    CIRCULAR_REFERENCE_LIMIT, DEFAULT_CONSTRUCTOR_ARGUMENTS, ENABLE_DEFAULT_GROUPS, GROUPS,
    IGNORED_ATTRIBUTES, IGNORED_GROUPS, OBJECT_TO_POPULATE, REQUIRE_ALL_PROPERTIES,
};
use php2rs_rustfony_serializer::php::Callback;
use rstest::rstest;

use crate::normalizer::support::expect_error;

/// `new class extends AbstractNormalizerContextBuilder {}`.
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

/// `static function (): void {}`.
fn closure() -> Value {
    Value::new_object(Callback::new(|_| Ok(Value::Null)))
}

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(true)]
#[case::with_null_values(false)]
fn testWithers(#[case] with_values: bool) {
    let Value::Object(object_to_populate) = StdClass::object(PhpArray::new()) else {
        unreachable!("new \\stdClass() is an object");
    };
    let callbacks = php_array![closure()];
    let handler = closure();
    let test_class = "Symfony\\Component\\Serializer\\Tests\\Context\\Normalizer\\AbstractNormalizerContextBuilderTest";
    let default_constructor_arguments = php_array![test_class => php_array!["foo" => "bar"]];

    let values = if with_values {
        php_array![
            CIRCULAR_REFERENCE_LIMIT => 12,
            OBJECT_TO_POPULATE => Value::Object(object_to_populate.clone()),
            GROUPS => php_array!["group"],
            ATTRIBUTES => php_array!["attribute1", "attribute2"],
            ALLOW_EXTRA_ATTRIBUTES => true,
            DEFAULT_CONSTRUCTOR_ARGUMENTS => default_constructor_arguments.clone(),
            CALLBACKS => callbacks.clone(),
            CIRCULAR_REFERENCE_HANDLER => handler.clone(),
            IGNORED_ATTRIBUTES => php_array!["attribute3"],
            REQUIRE_ALL_PROPERTIES => true,
            ENABLE_DEFAULT_GROUPS => false,
        ]
    } else {
        let mut values = PhpArray::new();
        for key in [
            CIRCULAR_REFERENCE_LIMIT,
            OBJECT_TO_POPULATE,
            GROUPS,
            ATTRIBUTES,
            ALLOW_EXTRA_ATTRIBUTES,
            DEFAULT_CONSTRUCTOR_ARGUMENTS,
            CALLBACKS,
            CIRCULAR_REFERENCE_HANDLER,
            IGNORED_ATTRIBUTES,
            REQUIRE_ALL_PROPERTIES,
            ENABLE_DEFAULT_GROUPS,
        ] {
            values.insert(key, Value::Null);
        }
        values
    };

    let context = ContextBuilder::default()
        .with_circular_reference_limit(with_values.then_some(12))
        .with_object_to_populate(with_values.then_some(object_to_populate))
        .with_groups(with_values.then(|| Value::Array(php_array!["group"])))
        .with_attributes(with_values.then(|| php_array!["attribute1", "attribute2"]))
        .unwrap()
        .with_allow_extra_attributes(with_values.then_some(true))
        .with_default_constructor_arguments(with_values.then_some(default_constructor_arguments))
        .with_callbacks(with_values.then_some(callbacks))
        .with_circular_reference_handler(with_values.then_some(handler))
        .with_ignored_attributes(with_values.then(|| php_array!["attribute3"]))
        .with_require_all_properties(with_values.then_some(true))
        .with_enable_default_groups(with_values.then_some(false))
        .to_array();
    assert_eq!(values, context);
}

#[test]
fn testCastSingleGroupToArray() {
    assert_eq!(
        php_array![GROUPS => php_array!["group"]],
        ContextBuilder::default()
            .with_groups(Some(Value::from("group")))
            .to_array()
    );
}

#[test]
fn testWithIgnoredGroups() {
    let with = |groups| {
        ContextBuilder::default()
            .with_ignored_groups(groups)
            .to_array()
    };
    assert_eq!(
        php_array![IGNORED_GROUPS => php_array!["internal"]],
        with(Some(Value::from("internal")))
    );
    assert_eq!(
        php_array![IGNORED_GROUPS => php_array!["a", "b"]],
        with(Some(Value::Array(php_array!["a", "b"])))
    );
    assert_eq!(php_array![IGNORED_GROUPS => Value::Null], with(None));
}

#[test]
fn testCannotSetNonStringAttributes() {
    expect_error(
        ContextBuilder::default().with_attributes(Some(php_array![
            "attribute",
            php_array!["nested attribute", 1]
        ])),
        "InvalidArgumentException",
        None,
    );
}
