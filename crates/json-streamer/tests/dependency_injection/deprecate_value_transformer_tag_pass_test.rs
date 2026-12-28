//! Port of Tests/DependencyInjection/DeprecateValueTransformerTagPassTest.php.
//!
//! Upstream: symfony/json-streamer Tests/DependencyInjection/DeprecateValueTransformerTagPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_json_streamer::dependency_injection::DeprecateValueTransformerTagPass;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface;

#[test]
fn testAddPropertyValueTransformerTagToLegacyValueTransformers() {
    let mut container = ContainerBuilder::new();
    for (id, arguments) in [
        ("json_streamer.stream_reader", php_array![Value::Null]),
        ("json_streamer.stream_writer", php_array![Value::Null]),
        (
            ".json_streamer.cache_warmer.streamer",
            php_array![Value::Null, Value::Null],
        ),
    ] {
        container
            .register(id, None)
            .unwrap()
            .set_arguments(arguments);
    }
    container
        .register("deprecated_tag_service", None)
        .unwrap()
        .add_tag("json_streamer.value_transformer", PhpArray::new());
    container
        .register("deprecated_and_new_tag_service", None)
        .unwrap()
        .add_tag("json_streamer.value_transformer", PhpArray::new())
        .add_tag("json_streamer.property_value_transformer", PhpArray::new());

    let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
        DeprecateValueTransformerTagPass::new().process(&mut container)
    });
    result.unwrap();
    let messages: Vec<String> = deprecations
        .iter()
        .map(|deprecation| String::from_utf8_lossy(&deprecation.message).into_owned())
        .collect();
    assert_eq!(
        vec![
            "Since symfony/json-streamer 8.1: The \"json_streamer.value_transformer\" tag is deprecated, use \"json_streamer.property_value_transformer\" instead on service \"deprecated_tag_service\"."
        ],
        messages
    );

    assert!(
        container
            .get_definition("deprecated_tag_service")
            .unwrap()
            .has_tag("json_streamer.property_value_transformer")
    );
}
