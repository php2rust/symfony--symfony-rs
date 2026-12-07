//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\DeprecateJsonStreamerValueTransformerTagPassTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/DeprecateJsonStreamerValueTransformerTagPassTest.php

use php_value::array::Key;
use php_value::{PhpArray, Value};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_framework_bundle::dependency_injection::compiler::DeprecateJsonStreamerValueTransformerTagPass;

#[test]
fn testAddPropertyValueTransformerTagToLegacyValueTransformers() {
    let mut container = ContainerBuilder::new();

    let null = || PhpArray::list([Value::Null]);
    container
        .register("json_streamer.stream_reader", None)
        .unwrap()
        .set_arguments(null());
    container
        .register("json_streamer.stream_writer", None)
        .unwrap()
        .set_arguments(null());
    container
        .register(".json_streamer.cache_warmer.streamer", None)
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null, Value::Null]));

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
        DeprecateJsonStreamerValueTransformerTagPass::new().process(&mut container)
    });
    result.unwrap();
    // expectUserDeprecationMessage()
    assert!(deprecations.iter().any(|d| d.message
        == b"Since symfony/json-streamer 8.1: The \"json_streamer.value_transformer\" tag is deprecated, use \"json_streamer.property_value_transformer\" instead on service \"deprecated_tag_service\"."));

    let tags = container
        .get_definition("deprecated_tag_service")
        .unwrap()
        .tags();
    assert!(tags.contains_key(&Key::from("json_streamer.property_value_transformer")));
}
