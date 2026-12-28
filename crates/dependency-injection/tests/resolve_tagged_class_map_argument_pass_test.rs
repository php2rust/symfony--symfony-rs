//! Tests/Compiler/ResolveTaggedClassMapArgumentPassTest.php at
//! symfony/dependency-injection v8.2.2. Names and assertions are
//! PHPUnit's. The fixture classes and their `#[AsTaggedItem]`
//! attributes are class metadata.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/ResolveTaggedClassMapArgumentPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::TaggedClassMapArgument;
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry,
};
use php2rs_rustfony_dependency_injection::compiler::{
    AS_TAGGED_ITEM, CompilerPassInterface, ResolveTaggedClassMapArgumentPass,
};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Definition, Error, ErrorKind};

const BAR: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\BarTagClass";
const BAZ: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\BazTagClass";
const FOO: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooTagClass";
const INT: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\IntTagClass";
const QUX: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\QuxTagClass";
const ORDERED_BEFORE_BAR: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\ResourceOrderedBeforeBar";

fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("stdClass"));
    for (name, items) in [
        (BAR, vec![php_array!["bar_tag_class"]]),
        (
            BAZ,
            vec![php_array!["index" => "baz_tag_class", "priority" => 20_i64]],
        ),
        (FOO, vec![php_array!["foo_tag_class"]]),
        (INT, vec![]),
        (
            QUX,
            vec![
                php_array!["index" => "qux_one", "priority" => 30_i64],
                php_array!["qux_two"],
            ],
        ),
        (ORDERED_BEFORE_BAR, vec![php_array!["before" => BAR]]),
    ] {
        let mut class = ClassMetadata::class(name);
        class.attributes = items
            .into_iter()
            .map(|arguments| AttributeMetadata {
                class: AS_TAGGED_ITEM.to_string(),
                arguments,
            })
            .collect();
        registry.add_class(class);
    }
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// `$container->register($class, $class)->addResourceTag($tag, $attributes)`.
fn resource(
    container: &mut ContainerBuilder,
    class: &str,
    tag: &str,
    attributes: PhpArray,
) -> Definition {
    let definition = container.register(class, Some(class)).unwrap();
    definition.add_resource_tag(tag, attributes);
    definition
}

/// Runs the pass for the service `service`, whose argument is `argument`.
fn process(
    container: &mut ContainerBuilder,
    argument: &TaggedClassMapArgument,
) -> Result<TaggedClassMapArgument, Error> {
    container
        .register("service", Some("stdClass"))
        .unwrap()
        .set_arguments(PhpArray::list([argument.to_value()]));

    ResolveTaggedClassMapArgumentPass::new().process(container)?;

    let resolved = container
        .get_definition("service")
        .unwrap()
        .argument(0)
        .unwrap();
    Ok(TaggedClassMapArgument::from_value(&resolved).unwrap())
}

/// The argument for the tag and the index attribute, and `exclude`.
fn argument(tag: &str, index: Option<&str>, exclude: &[&str]) -> TaggedClassMapArgument {
    TaggedClassMapArgument::new(
        tag,
        index,
        exclude.iter().map(|s| (*s).to_owned()).collect(),
    )
}

#[track_caller]
fn assert_map(
    container: &mut ContainerBuilder,
    argument: impl Fn() -> TaggedClassMapArgument,
    map: &[(&str, &str)],
) {
    let actual = process(container, &argument()).unwrap();

    let mut values = PhpArray::new();
    for (index, class) in map {
        values.insert(*index, Value::from(*class));
    }
    assert!(
        Value::Array(values.clone()).identical(&Value::Array(actual.values())),
        "{:?}",
        actual.values()
    );
    let expected = argument();
    expected.set_values(values);
    assert!(loose_equals(&expected.to_value(), &actual.to_value()));
}

#[test]
fn testProcess() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", php_array!["key" => "bar"]);
    resource(&mut container, FOO, "my_tag", php_array!["key" => "foo"]);

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("bar", BAR), ("foo", FOO)],
    );
}

#[test]
fn testProcessAppliesBeforeAndAfterConstraints() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", php_array!["key" => "bar"]);
    resource(&mut container, FOO, "my_tag", php_array!["key" => "foo"]);
    resource(
        &mut container,
        INT,
        "my_tag",
        php_array!["key" => "int", "before" => BAR],
    );

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("int", INT), ("bar", BAR), ("foo", FOO)],
    );
}

#[test]
fn testProcessReadsBeforeAndAfterFromAsTaggedItem() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", php_array!["key" => "bar"]);
    resource(
        &mut container,
        ORDERED_BEFORE_BAR,
        "my_tag",
        php_array!["key" => "first"],
    )
    .set_autoconfigured(true);

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("first", ORDERED_BEFORE_BAR), ("bar", BAR)],
    );
}

#[test]
fn testProcessReportsAConstraintContradictingAnExplicitPriority() {
    let mut container = container();
    resource(
        &mut container,
        BAR,
        "my_tag",
        php_array!["key" => "bar", "priority" => 10_i64],
    );
    resource(
        &mut container,
        FOO,
        "my_tag",
        php_array!["key" => "foo", "priority" => 0_i64, "before" => BAR],
    );

    let e = process(&mut container, &argument("my_tag", Some("key"), &[])).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    assert!(
        e.message().contains(&format!(
            "Cannot order the services tagged \"my_tag\": the priority of \"{FOO}\" (0) contradicts its \"before\" constraint on \"{BAR}\" (10)"
        )),
        "{}",
        e.message()
    );
}

#[test]
fn testProcessWithDefaultIndexAttribute() {
    let mut container = container();
    resource(
        &mut container,
        BAR,
        "app.my_tag",
        php_array!["my_tag" => "bar"],
    );
    resource(
        &mut container,
        FOO,
        "app.my_tag",
        php_array!["my_tag" => "foo"],
    );

    assert_map(
        &mut container,
        || argument("app.my_tag", None, &[]),
        &[("bar", BAR), ("foo", FOO)],
    );
}

#[test]
fn testProcessFallsBackToAsTaggedItemIndex() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", PhpArray::new()).set_autoconfigured(true);
    resource(&mut container, FOO, "my_tag", php_array!["key" => "foo"]).set_autoconfigured(true);

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("bar_tag_class", BAR), ("foo", FOO)],
    );
}

#[test]
fn testProcessFallsBackToClassName() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", PhpArray::new());

    assert_map(
        &mut container,
        || argument("my_tag", None, &[]),
        &[(BAR, BAR)],
    );
}

#[test]
fn testProcessResolvesParameters() {
    let mut container = container();
    container
        .set_parameter("my_key", Value::from("bar"))
        .unwrap();
    resource(
        &mut container,
        BAR,
        "my_tag",
        php_array!["key" => "%my_key%"],
    );

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("bar", BAR)],
    );
}

#[test]
fn testProcessWithExclude() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", php_array!["key" => "bar"]);
    resource(&mut container, FOO, "my_tag", php_array!["key" => "foo"]);

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[FOO]),
        &[("bar", BAR)],
    );
}

#[test]
fn testProcessSortsByPriority() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", php_array!["key" => "bar"]);
    resource(
        &mut container,
        FOO,
        "my_tag",
        php_array!["key" => "foo", "priority" => 10_i64],
    );

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("foo", FOO), ("bar", BAR)],
    );
}

#[test]
fn testProcessHighestPriorityWinsOnDuplicateIndex() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", php_array!["key" => "same"]);
    resource(
        &mut container,
        FOO,
        "my_tag",
        php_array!["key" => "same", "priority" => 10_i64],
    );

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("same", FOO)],
    );
}

#[test]
fn testProcessFallsBackToAsTaggedItemPriority() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", php_array!["key" => "bar"]);
    resource(&mut container, BAZ, "my_tag", PhpArray::new()).set_autoconfigured(true);

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("baz_tag_class", BAZ), ("bar", BAR)],
    );
}

#[test]
fn testProcessWithRepeatedAsTaggedItemAttributes() {
    let mut container = container();
    resource(&mut container, BAR, "my_tag", php_array!["key" => "bar"]);
    resource(&mut container, QUX, "my_tag", PhpArray::new()).set_autoconfigured(true);

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("qux_one", QUX), ("qux_two", QUX), ("bar", BAR)],
    );
}

#[test]
fn testProcessSkipsAbstractResources() {
    let mut container = container();
    container
        .register(".abstract.resource", Some(FOO))
        .unwrap()
        .set_abstract(true)
        .add_resource_tag("my_tag", php_array!["key" => "foo"]);
    resource(&mut container, BAR, "my_tag", php_array!["key" => "bar"]);

    assert_map(
        &mut container,
        || argument("my_tag", Some("key"), &[]),
        &[("bar", BAR)],
    );
}

#[test]
fn testProcessThrowsOnNonExcludedService() {
    let mut container = container();
    container
        .register(BAR, Some(BAR))
        .unwrap()
        .add_tag("my_tag", php_array!["key" => "bar"]);

    let e = process(&mut container, &argument("my_tag", Some("key"), &[])).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    assert!(
        e.message().contains(&format!(
            "The resource \"{BAR}\" tagged \"my_tag\" is missing the \"container.excluded\" tag; did you mean to use \"resource_tags\" instead of \"tags\"?"
        )),
        "{}",
        e.message()
    );
}
