//! Port of Tests/DependencyInjection/TransformerPassTest.php.
//!
//! The classes are class metadata: json-streamer's own from
//! `services::register_classes`, and the fixture
//! `BooleanToStringValueTransformer`, which implements
//! `PropertyValueTransformerInterface`.
//!
//! Upstream: symfony/json-streamer Tests/DependencyInjection/TransformerPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_json_streamer::dependency_injection::transformer_pass::TransformerPass;
use php2rs_rustfony_json_streamer::dependency_injection::{
    PROPERTY_VALUE_TRANSFORMER_INTERFACE, VALUE_OBJECT_TRANSFORMER_INTERFACE, services,
};
use php2rs_rustfony_json_streamer::transformer::{
    DateTimeValueObjectTransformer, ValueObjectTransformerInterface,
};
use rstest::{fixture, rstest};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, ErrorKind, Reference};

use crate::fixtures::transformer_class;

/// A container with the stream reader, the stream writer and the cache
/// warmer.
#[fixture]
fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    services::register_classes(&mut registry);
    registry.add_class(
        ClassMetadata::class(&transformer_class("BooleanToStringValueTransformer"))
            .with_interfaces(&[PROPERTY_VALUE_TRANSFORMER_INTERFACE]),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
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
}

/// `$container->getDefinition($id)->getArgument(0)->getValues()`.
fn locator_values(container: &ContainerBuilder, id: &str) -> PhpArray {
    let argument = container.get_definition(id).unwrap().argument(0).unwrap();
    ServiceLocatorArgument::from_value(&argument)
        .expect("a ServiceLocatorArgument")
        .values()
}

#[test]
fn testDoNothingIfStreamWriterNotDefined() {
    let mut container = ContainerBuilder::new();
    container
        .register("json_streamer.stream_reader", None)
        .unwrap()
        .set_arguments(php_array![Value::Null]);

    TransformerPass::new().process(&mut container).unwrap();

    assert_eq!(
        php_array![Value::Null],
        container
            .get_definition("json_streamer.stream_reader")
            .unwrap()
            .arguments()
    );
}

#[rstest]
fn testCollectPropertyTransformers(mut container: ContainerBuilder) {
    container
        .register("my_transformer", None)
        .unwrap()
        .set_class(Some(&transformer_class("BooleanToStringValueTransformer")))
        .add_tag("json_streamer.property_value_transformer", PhpArray::new());

    TransformerPass::new().process(&mut container).unwrap();

    let map = locator_values(&container, "json_streamer.stream_reader");
    assert_eq!(
        Some(format!(
            "{:?}",
            Value::from(Reference::new("my_transformer"))
        )),
        map.get(&Key::from("my_transformer"))
            .map(|reference| format!("{reference:?}"))
    );
}

#[rstest]
fn testCollectValueObjectTransformers(mut container: ContainerBuilder) {
    container
        .register("my_object_transformer", None)
        .unwrap()
        .set_class(Some(DateTimeValueObjectTransformer.class()))
        .add_tag("json_streamer.value_object_transformer", PhpArray::new());

    TransformerPass::new().process(&mut container).unwrap();

    let map = locator_values(&container, "json_streamer.stream_writer");
    assert_eq!(
        Some(format!(
            "{:?}",
            Value::from(Reference::new("my_object_transformer"))
        )),
        map.get(&Key::from(
            DateTimeValueObjectTransformer.value_object_class_name()
        ))
        .map(|reference| format!("{reference:?}"))
    );
}

/// Registers `$id` as a `stdClass` tagged `$tag`, and checks that the
/// pass refuses it.
fn assert_throws_on_invalid(mut container: ContainerBuilder, id: &str, tag: &str, interface: &str) {
    container
        .register(id, None)
        .unwrap()
        .set_class(Some("stdClass"))
        .add_tag(tag, PhpArray::new());

    let error = TransformerPass::new().process(&mut container).unwrap_err();

    assert_eq!(
        (
            &ErrorKind::InvalidArgument,
            format!("The service \"{id}\" tagged \"{tag}\" must implement \"{interface}\".")
        ),
        (error.kind(), error.message())
    );
}

#[rstest]
fn testThrowOnInvalidPropertyTransformer(container: ContainerBuilder) {
    assert_throws_on_invalid(
        container,
        "invalid_transformer",
        "json_streamer.property_value_transformer",
        PROPERTY_VALUE_TRANSFORMER_INTERFACE,
    );
}

#[rstest]
fn testThrowOnInvalidValueObjectTransformer(container: ContainerBuilder) {
    assert_throws_on_invalid(
        container,
        "invalid_object_transformer",
        "json_streamer.value_object_transformer",
        VALUE_OBJECT_TRANSFORMER_INTERFACE,
    );
}
