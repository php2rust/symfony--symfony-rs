//! `JsonDescriptorTest` (route and container tests): the fixture and the output are
//! compared as `json_encode(json_decode($json), \JSON_PRETTY_PRINT)`.
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/JsonDescriptorTest.php

use php2rs_compatibility_tools::value::json::{
    JSON_PRETTY_PRINT, decode_assoc, decode_object, encode,
};
use php2rs_compatibility_tools::value::{Key, Value, php_array};
use php2rs_rustfony_framework_bundle::console::descriptor::descriptor::{
    Describable, DescribeOptions,
};
use php2rs_rustfony_framework_bundle::console::descriptor::json_descriptor::JsonDescriptor;
use rstest::rstest;
use symfony_dependency_injection::Definition;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::reference::Parameter;
use symfony_expression_language::Expression;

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

/// `new Parameter('kernel.secret')` and its description.
fn parameter() -> (Value, Value) {
    (
        Value::from(Parameter::new("kernel.secret")),
        php_array!["type" => "parameter", "id" => "kernel.secret"].into(),
    )
}

/// `new Expression('service("foo").bar()')` and its description.
fn expression() -> (Value, Value) {
    let text = r#"service("foo").bar()"#;
    (
        Value::new_object(Expression::new(text)),
        php_array!["type" => "expression", "text" => text].into(),
    )
}

#[rstest]
#[case::parameter(parameter().0, parameter().1)]
#[case::expression(expression().0, expression().1)]
#[case::array(
    Value::from(php_array!["a" => parameter().0, "b" => expression().0]),
    Value::from(php_array!["a" => parameter().1, "b" => expression().1]),
)]
#[case::iterator(
    IteratorArgument::new(php_array![parameter().0, expression().0]).to_value(),
    Value::from(php_array![parameter().1, expression().1]),
)]
#[case::string(Value::from("%env(FOO)%"), Value::from("%env(FOO)%"))]
fn testDescribeDefinitionArgument(#[case] argument: Value, #[case] expected: Value) {
    let definition = Definition::with_class("stdClass");
    definition.set_arguments(php_array![argument]);

    let output = describe_with(
        &mut JsonDescriptor,
        FORMAT,
        Describable::Definition(&definition),
        DescribeOptions::default(),
    );

    let decoded = decode_assoc(output.as_bytes(), 512, false).unwrap();
    let arguments = decoded
        .as_array()
        .and_then(|a| a.get(&Key::from("arguments")))
        .unwrap();
    assert!(
        Value::from(php_array![expected]).identical(arguments),
        "{output}"
    );
}
