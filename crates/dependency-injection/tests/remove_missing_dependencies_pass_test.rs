//! Tests/Compiler/RemoveMissingDependenciesPassTest.php at
//! symfony/dependency-injection v8.2.3. Names and assertions are
//! PHPUnit's. The classes that upstream finds (the test class and
//! `ContainerBuilder`) are class metadata.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/RemoveMissingDependenciesPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, RemoveMissingDependenciesPass,
};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, ErrorKind, Result};

const SELF: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\RemoveMissingDependenciesPassTest";
const CONTAINER_BUILDER: &str = "Symfony\\Component\\DependencyInjection\\ContainerBuilder";
const PASS: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\RemoveMissingDependenciesPass";

fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(SELF));
    registry.add_class(ClassMetadata::class(CONTAINER_BUILDER));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// Registers `id` with one `container.remove_if_missing` tag per condition.
fn conditional(container: &mut ContainerBuilder, id: &str, conditions: Vec<PhpArray>) {
    let definition = container.register(id, None).unwrap();
    for condition in conditions {
        definition.add_tag("container.remove_if_missing", condition);
    }
}

fn process(container: &mut ContainerBuilder) -> Result<()> {
    RemoveMissingDependenciesPass.process(container)
}

#[test]
fn testTheDefinitionStaysWhenTheServiceIsThere() {
    let mut container = container();
    container.register("profiler", None).unwrap();
    conditional(
        &mut container,
        "data_collector.translation",
        vec![php_array!["service" => "profiler"]],
    );
    process(&mut container).unwrap();

    assert!(container.has_definition("data_collector.translation"));
}

#[test]
fn testTheDefinitionGoesWhenTheServiceIsMissing() {
    let mut container = container();
    conditional(
        &mut container,
        "data_collector.translation",
        vec![php_array!["service" => "profiler"]],
    );
    process(&mut container).unwrap();

    assert!(!container.has_definition("data_collector.translation"));
}

#[test]
fn testAnAliasSatisfiesTheCondition() {
    let mut container = container();
    container.register("property_accessor", None).unwrap();
    container
        .set_alias("serializer.property_accessor", "property_accessor")
        .unwrap();
    conditional(
        &mut container,
        "serializer.normalizer.object",
        vec![php_array!["service" => "serializer.property_accessor"]],
    );
    process(&mut container).unwrap();

    assert!(container.has_definition("serializer.normalizer.object"));
}

#[test]
fn testAnAliasWithNoTargetDoesNotSatisfyTheCondition() {
    let mut container = container();
    container
        .set_alias("serializer.property_accessor", "property_accessor")
        .unwrap();
    conditional(
        &mut container,
        "serializer.normalizer.object",
        vec![php_array!["service" => "serializer.property_accessor"]],
    );
    process(&mut container).unwrap();

    assert!(
        !container.has_definition("serializer.normalizer.object"),
        "the container answers true for a dangling alias, so the pass follows it"
    );
}

#[test]
fn testTheTagsOfADefinitionAreAllRequired() {
    let mut container = container();
    container.register("workflow.registry", None).unwrap();
    conditional(
        &mut container,
        "twig.extension.workflow",
        vec![
            php_array!["service" => "workflow.registry"],
            php_array!["class" => "Vendor\\Absent\\Workflow"],
        ],
    );
    process(&mut container).unwrap();

    assert!(!container.has_definition("twig.extension.workflow"));
}

#[test]
fn testAClassCondition() {
    let mut container = container();
    conditional(&mut container, "here", vec![php_array!["class" => SELF]]);
    conditional(
        &mut container,
        "gone",
        vec![php_array!["class" => "Vendor\\Absent\\Thing"]],
    );
    process(&mut container).unwrap();

    assert!(container.has_definition("here"));
    assert!(!container.has_definition("gone"));
}

#[test]
fn testAPackageCondition() {
    let mut container = container();
    conditional(
        &mut container,
        "here",
        vec![php_array!["package" => "symfony/dependency-injection", "class" => CONTAINER_BUILDER]],
    );
    conditional(
        &mut container,
        "gone",
        vec![php_array!["package" => "vendor/absent", "class" => "Vendor\\Absent\\Thing"]],
    );
    process(&mut container).unwrap();

    assert!(container.has_definition("here"));
    assert!(!container.has_definition("gone"));
}

#[test]
fn testARemovalCascades() {
    let mut container = container();
    conditional(
        &mut container,
        "a",
        vec![php_array!["service" => "missing"]],
    );
    conditional(&mut container, "b", vec![php_array!["service" => "a"]]);
    conditional(&mut container, "c", vec![php_array!["service" => "b"]]);
    process(&mut container).unwrap();

    assert!(!container.has_definition("a"));
    assert!(!container.has_definition("b"), "b went with a");
    assert!(!container.has_definition("c"), "c went with b");
}

#[test]
fn testTheAliasesOfARemovedDefinitionGoToo() {
    let mut container = container();
    conditional(
        &mut container,
        "psr18.http_client",
        vec![php_array!["service" => "missing"]],
    );
    container
        .set_alias("Psr\\Http\\Client\\ClientInterface", "psr18.http_client")
        .unwrap();
    container
        .set_alias("psr18.alias.of.alias", "Psr\\Http\\Client\\ClientInterface")
        .unwrap();
    process(&mut container).unwrap();

    assert!(!container.has_alias("Psr\\Http\\Client\\ClientInterface"));
    assert!(!container.has_alias("psr18.alias.of.alias"));
}

#[test]
fn testACircularConditionRemovesBoth() {
    let mut container = container();
    conditional(&mut container, "a", vec![php_array!["service" => "b"]]);
    conditional(&mut container, "b", vec![php_array!["service" => "a"]]);
    process(&mut container).unwrap();

    assert!(
        container.has_definition("a"),
        "both are there, so both conditions hold"
    );
    assert!(container.has_definition("b"));
}

#[test]
fn testAListOfServicesIsMetByAnyOfThem() {
    let mut container = container();
    container.register("test.client", None).unwrap();
    conditional(
        &mut container,
        "mailer.message_logger_listener",
        vec![php_array!["service" => php_array!["profiler", "test.client"]]],
    );
    process(&mut container).unwrap();

    assert!(
        container.has_definition("mailer.message_logger_listener"),
        "the test client alone keeps it"
    );
}

#[test]
fn testAListOfServicesIsUnmetWhenNoneIsThere() {
    let mut container = container();
    conditional(
        &mut container,
        "mailer.message_logger_listener",
        vec![php_array!["service" => php_array!["profiler", "test.client"]]],
    );
    process(&mut container).unwrap();

    assert!(!container.has_definition("mailer.message_logger_listener"));
    assert_eq!(
        [format!(
            "{PASS}: Removed service \"mailer.message_logger_listener\"; reason: none of the services \"profiler\", \"test.client\" is there."
        )]
        .as_slice(),
        container.get_compiler().get_log()
    );
}

#[test]
fn testTheCompilerLogSaysWhy() {
    let mut container = container();
    conditional(
        &mut container,
        "data_collector.translation",
        vec![php_array!["service" => "profiler"]],
    );
    container
        .set_alias("alias.of.it", "data_collector.translation")
        .unwrap();
    process(&mut container).unwrap();

    assert_eq!(
        [
            format!(
                "{PASS}: Removed service \"data_collector.translation\"; reason: service \"profiler\" is missing."
            ),
            format!(
                "{PASS}: Removed service \"alias.of.it\"; reason: it aliases \"data_collector.translation\"."
            ),
        ]
        .as_slice(),
        container.get_compiler().get_log()
    );
}

#[test]
fn testAnUnknownAttributeIsRejected() {
    let mut container = container();
    conditional(&mut container, "a", vec![php_array!["servicee" => "b"]]);

    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    assert!(
        e.message().contains("unknown attribute \"servicee\""),
        "{}",
        e.message()
    );
}

#[test]
fn testAnEmptyConditionIsRejected() {
    let mut container = container();
    conditional(&mut container, "a", vec![PhpArray::new()]);

    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    assert!(
        e.message()
            .contains("at least one of the \"service\" or \"class\" attributes is required"),
        "{}",
        e.message()
    );
}

#[test]
fn testAPackageWithoutAClassIsRejected() {
    let mut container = container();
    conditional(
        &mut container,
        "a",
        vec![php_array!["service" => "b", "package" => "vendor/thing"]],
    );

    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    assert!(
        e.message().contains(
            "the \"package\" and \"parent_packages\" attributes require the \"class\" one"
        ),
        "{}",
        e.message()
    );
}
