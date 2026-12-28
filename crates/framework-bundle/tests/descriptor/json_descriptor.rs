//! `JsonDescriptorTest` (route and container tests): the fixture and the output are
//! compared as `json_encode(json_decode($json), \JSON_PRETTY_PRINT)`.
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/JsonDescriptorTest.php

use php2rs_compatibility_tools::value::json::{JSON_PRETTY_PRINT, decode_object, encode};
use php2rs_rustfony_framework_bundle::console::descriptor::descriptor::{
    Describable, DescribeOptions,
};
use php2rs_rustfony_framework_bundle::console::descriptor::json_descriptor::JsonDescriptor;

use super::{
    describe_with, fixture, raw_text, route_collections, route_collections_by_http_method, routes,
};

const FORMAT: &str = "json";

/// `json_encode(json_decode($json), \JSON_PRETTY_PRINT)`.
fn pretty(json: &str) -> String {
    let decoded = decode_object(json.as_bytes(), 512, false).unwrap();
    encode(&decoded, JSON_PRETTY_PRINT, 512)
        .unwrap()
        .json
        .unwrap()
}

fn assert_description(expected: &str, object: Describable<'_>, options: DescribeOptions<'_>) {
    let actual = describe_with(&mut JsonDescriptor, FORMAT, object, options);
    assert_eq!(pretty(expected), pretty(&actual));
}

#[test]
fn testDescribeRouteCollection() {
    for (name, routes) in route_collections() {
        assert_description(
            &fixture(&format!("{name}.{FORMAT}")),
            Describable::RouteCollection(&routes),
            raw_text(),
        );
    }
}

#[test]
fn testDescribeRouteCollectionWithHttpMethodFilter() {
    for (method, name, routes) in route_collections_by_http_method() {
        assert_description(
            &fixture(&format!("{name}.{FORMAT}")),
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
        assert_description(
            &fixture(&format!("{name}.{FORMAT}")),
            Describable::Route(&route),
            raw_text(),
        );
    }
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
