//! Tests/Compiler/AddBehaviorDescribingTagsPassTest.php at
//! symfony/dependency-injection v8.2.3. Names and assertions are
//! PHPUnit's.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/AddBehaviorDescribingTagsPassTest.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::compiler::{
    AddBehaviorDescribingTagsPass, CompilerPassInterface, DecoratorServicePass,
    ResolveInstanceofConditionalsPass,
};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior};

fn list(items: &[&str]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|t| Value::from(*t))))
}

fn tags(items: &[&str]) -> Vec<String> {
    items.iter().map(|t| (*t).to_string()).collect()
}

#[test]
fn testProcessSetsParameter() {
    let mut container = ContainerBuilder::new();

    AddBehaviorDescribingTagsPass::new(tags(&["kernel.event_subscriber", "kernel.reset"]))
        .process(&mut container)
        .unwrap();

    assert!(
        list(&[
            "proxy",
            "container.do_not_inline",
            "container.service_locator",
            "container.service_subscriber",
            "container.service_subscriber.locator",
            "container.decoration_order",
            "kernel.event_subscriber",
            "kernel.reset",
        ])
        .identical(
            &container
                .get_parameter("container.behavior_describing_tags")
                .unwrap()
        )
    );
}

#[test]
fn testMultiplePassesMerge() {
    let mut container = ContainerBuilder::new();

    AddBehaviorDescribingTagsPass::new(tags(&["kernel.event_subscriber", "kernel.reset"]))
        .process(&mut container)
        .unwrap();
    AddBehaviorDescribingTagsPass::new(tags(&["kernel.locale_aware"]))
        .process(&mut container)
        .unwrap();

    assert!(
        list(&[
            "proxy",
            "container.do_not_inline",
            "container.service_locator",
            "container.service_subscriber",
            "container.service_subscriber.locator",
            "container.decoration_order",
            "kernel.event_subscriber",
            "kernel.reset",
            "kernel.locale_aware",
        ])
        .identical(
            &container
                .get_parameter("container.behavior_describing_tags")
                .unwrap()
        )
    );
}

#[test]
fn testProcessWithExistingParameter() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter(
            "container.behavior_describing_tags",
            list(&["existing.tag"]),
        )
        .unwrap();

    AddBehaviorDescribingTagsPass::new(tags(&["new.tag"]))
        .process(&mut container)
        .unwrap();

    assert!(
        list(&["existing.tag", "new.tag"]).identical(
            &container
                .get_parameter("container.behavior_describing_tags")
                .unwrap()
        )
    );
}

#[test]
fn testDefaultTagsLetInstanceofConditionalsOrderDecorators() {
    let mut classes = ClassRegistry::new();
    classes.add_class(ClassMetadata::class("stdClass"));
    classes.add_class(ClassMetadata::interface("Countable"));
    classes.add_class(ClassMetadata::class("ArrayObject").with_interfaces(&["Countable"]));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(std::sync::Arc::new(classes));
    container.register("foo", Some("stdClass")).unwrap();
    let order = php_array!["within" => php_array!["other_decorator"]];
    let conditional = Definition::child("");
    conditional.add_tag("container.decoration_order", order.clone());
    container
        .register("decorator", Some("ArrayObject"))
        .unwrap()
        .set_decorated_service(Some("foo"), None, 0, InvalidBehavior::Exception)
        .unwrap()
        .set_instanceof_conditionals(php_array!["Countable" => conditional.to_value()]);

    AddBehaviorDescribingTagsPass::new(Vec::new())
        .process(&mut container)
        .unwrap();
    ResolveInstanceofConditionalsPass
        .process(&mut container)
        .unwrap();

    let tags = container
        .get_definition("decorator")
        .unwrap()
        .tags()
        .get(&Key::from("container.decoration_order"))
        .cloned()
        .unwrap();
    assert!(Value::from(php_array![order]).identical(&tags), "{tags:?}");
}

#[test]
fn testDefaultTagsCoverServiceSubscriberLocatorAndProxyTagsKeptByDecoratorServicePass() {
    let mut container = ContainerBuilder::new();
    container
        .register("foo", None)
        .unwrap()
        .set_tags(php_array![
            "proxy" => "foo",
            "container.service_subscriber" => php_array![],
            "container.service_subscriber.locator" => php_array![],
            "bar" => php_array!["attr" => "baz"],
        ]);
    container
        .register("baz", None)
        .unwrap()
        .set_tags(php_array!["foobar" => php_array!["attr" => "bar"]])
        .set_decorated_service(Some("foo"), None, 0, InvalidBehavior::Exception)
        .unwrap();

    AddBehaviorDescribingTagsPass::new(Vec::new())
        .process(&mut container)
        .unwrap();
    DecoratorServicePass::new().process(&mut container).unwrap();

    let expected = php_array![
        "proxy" => "foo",
        "container.service_subscriber" => php_array![],
        "container.service_subscriber.locator" => php_array![],
    ];
    let actual = container.get_definition("baz.inner").unwrap().tags();
    assert!(
        loose_equals(&Value::Array(expected), &Value::Array(actual.clone())),
        "{actual:?}"
    );
    let expected = php_array![
        "bar" => php_array!["attr" => "baz"],
        "foobar" => php_array!["attr" => "bar"],
        "container.decorator" => php_array![php_array!["id" => "foo", "inner" => "baz.inner"]],
    ];
    let actual = container.get_definition("baz").unwrap().tags();
    assert!(
        loose_equals(&Value::Array(expected), &Value::Array(actual.clone())),
        "{actual:?}"
    );
}
