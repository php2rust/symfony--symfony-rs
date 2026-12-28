//! `XmlDescriptorTest` (route and container tests).
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/XmlDescriptorTest.php

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::console::descriptor::descriptor::{
    Describable, DescribeOptions,
};
use php2rs_rustfony_framework_bundle::console::descriptor::xml_descriptor::XmlDescriptor;
use symfony_dependency_injection::container_builder::ContainerBuilder;

use super::{
    assert_text_description, fixture, raw_text, route_collections,
    route_collections_by_http_method, routes,
};
use crate::micro_kernel_trait::TempDir;

const FORMAT: &str = "xml";

#[test]
fn testDescribeRouteCollection() {
    for (name, routes) in route_collections() {
        let expected = fixture(&format!("{name}.{FORMAT}"));
        assert_text_description(
            &mut XmlDescriptor,
            FORMAT,
            &expected,
            Describable::RouteCollection(&routes),
            raw_text(),
        );
    }
}

#[test]
fn testDescribeRouteCollectionWithHttpMethodFilter() {
    for (method, name, routes) in route_collections_by_http_method() {
        let expected = fixture(&format!("{name}.{FORMAT}"));
        assert_text_description(
            &mut XmlDescriptor,
            FORMAT,
            &expected,
            Describable::RouteCollection(&routes),
            DescribeOptions {
                method,
                ..raw_text()
            },
        );
    }
}

#[test]
fn testDescribeRoute() {
    for (name, route) in routes() {
        let expected = fixture(&format!("{name}.{FORMAT}"));
        assert_text_description(
            &mut XmlDescriptor,
            FORMAT,
            &expected,
            Describable::Route(&route),
            raw_text(),
        );
    }
}

/// `assertDescription()`: the trimmed texts.
fn assert_description(expected: &str, object: Describable<'_>, options: DescribeOptions<'_>) {
    assert_text_description(&mut XmlDescriptor, FORMAT, expected, object, options);
}

#[test]
fn testDescribeContainerParameters() {
    super::describe_container_parameters(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerBuilder() {
    super::describe_container_builder(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerExistingClassDefinition() {
    super::describe_container_existing_class_definition(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerDefinitionWithTaggedClassMap() {
    super::describe_container_definition_with_tagged_class_map(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerDefinition() {
    super::describe_container_definition(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerDefinitionWithArgumentsShown() {
    super::describe_container_definition_with_arguments_shown(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerAlias() {
    super::describe_container_alias(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerDefinitionWhichIsAnAlias() {
    super::describe_container_definition_which_is_an_alias(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerParameter() {
    super::describe_container_parameter(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerBuilderWithPriorityTags() {
    super::describe_container_builder_with_priority_tags(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerBuilderWithTaggedItemPriorityTags() {
    super::describe_container_builder_with_tagged_item_priority_tags(FORMAT, assert_description);
}

#[test]
fn testGetDeprecations() {
    super::get_deprecations(FORMAT, assert_description);
}

#[test]
fn testGetClassDescription() {
    super::get_class_description();
}

#[test]
fn testDescribeEventDispatcher() {
    super::describe_event_dispatcher(FORMAT, assert_description);
}

#[test]
fn testDescribeCallable() {
    super::describe_callable(FORMAT, assert_description);
}

#[test]
fn testDescribeDeprecatedCallable() {
    super::describe_deprecated_callable(FORMAT, assert_description);
}

#[test]
fn testDescribeContainerDeprecationsWithAmpersands() {
    let dir = TempDir::new("sf_xml_descriptor_test");
    let logs = PhpArray::list([Value::Array(php_array![
        "type" => 16384,
        "message" => "The \"Foo&Bar\" class is deprecated, use \"Foo&amp;Baz\" instead.",
        "file" => "/path/to/R&D/file.php",
        "line" => 39,
        "trace" => Value::Array(PhpArray::new()),
        "count" => 1,
    ])]);
    std::fs::write(
        format!("{}/XmlDescriptorTestDeprecations.log", dir.0),
        serialize(&Value::Array(logs)).as_bytes(),
    )
    .unwrap();

    let mut builder = ContainerBuilder::new();
    builder
        .set_parameter("kernel.build_dir", dir.0.as_str())
        .unwrap();
    builder
        .set_parameter("kernel.container_class", "XmlDescriptorTest")
        .unwrap();
    let xml = super::describe_with(
        &mut XmlDescriptor,
        FORMAT,
        Describable::ContainerBuilder(&mut builder),
        DescribeOptions {
            deprecations: true,
            ..DescribeOptions::default()
        },
    );

    assert!(
        xml.contains(
            "<message>The \"Foo&amp;Bar\" class is deprecated, use \"Foo&amp;amp;Baz\" instead.</message>"
        ),
        "{xml}"
    );
    assert!(
        xml.contains("<file>/path/to/R&amp;D/file.php</file>"),
        "{xml}"
    );
}
