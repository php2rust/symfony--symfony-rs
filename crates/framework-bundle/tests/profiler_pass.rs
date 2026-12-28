//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\ProfilerPassTest.php.
//!
//! The data provider's two anonymous collectors are classes in the class
//! registry: one implementing `TemplateAwareDataCollectorInterface`, one
//! extending `AbstractDataCollector`, both with a static `getTemplate()`
//! returning "foo". Their `getName()` returns `static::class`; the last
//! assertion compares that with the class of the service the container
//! builds.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/ProfilerPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::{
    ProfilerPass, TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, ResolveChildDefinitionsPass, ResolveInstanceofConditionalsPass,
};
use symfony_dependency_injection::{ContainerBuilder, ErrorKind, InvalidBehavior};

const DATA_COLLECTOR_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollectorInterface";
const DATA_COLLECTOR: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollector";
const ABSTRACT_DATA_COLLECTOR: &str =
    "Symfony\\Bundle\\FrameworkBundle\\DataCollector\\AbstractDataCollector";

fn get_template() -> MethodMetadata {
    MethodMetadata::public("getTemplate")
        .with_static(true)
        .with_returns(Value::from("foo"))
}

fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    r.add_class(ClassMetadata::interface(DATA_COLLECTOR_INTERFACE));
    r.add_class(
        ClassMetadata::interface(TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE)
            .with_interfaces(&[DATA_COLLECTOR_INTERFACE]),
    );
    let mut data_collector =
        ClassMetadata::class(DATA_COLLECTOR).with_interfaces(&[DATA_COLLECTOR_INTERFACE]);
    data_collector.is_abstract = true;
    r.add_class(data_collector);
    let mut abstract_data_collector = ClassMetadata::class(ABSTRACT_DATA_COLLECTOR)
        .with_parent(DATA_COLLECTOR)
        .with_interfaces(&[TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE]);
    abstract_data_collector.is_abstract = true;
    r.add_class(abstract_data_collector);
    r.add_class(
        ClassMetadata::class("TemplateAwareDataCollector@anonymous")
            .with_interfaces(&[TEMPLATE_AWARE_DATA_COLLECTOR_INTERFACE])
            .with_method(get_template()),
    );
    r.add_class(
        ClassMetadata::class("AbstractDataCollector@anonymous")
            .with_parent(ABSTRACT_DATA_COLLECTOR)
            .with_method(get_template()),
    );
    Arc::new(r)
}

fn container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

/// Tests that collectors that specify a template but no "id" will throw
/// an exception (both are needed if the template is specified).
#[test]
fn testTemplateNoIdThrowsException() {
    let mut builder = container();
    builder.register("profiler", Some("ProfilerClass")).unwrap();
    builder
        .register("my_collector_service", None)
        .unwrap()
        .add_tag("data_collector", php_array!["template" => "foo"]);

    let mut profiler_pass = ProfilerPass::new();

    let e = profiler_pass.process(&mut builder).unwrap_err();
    assert_eq!(&ErrorKind::InvalidArgument, e.kind());
}

#[test]
fn testValidCollector() {
    let mut container = container();
    let profiler_definition = container
        .register("profiler", Some("ProfilerClass"))
        .unwrap();
    container
        .register("my_collector_service", None)
        .unwrap()
        .add_tag(
            "data_collector",
            php_array!["template" => "foo", "id" => "my_collector"],
        );

    let mut profiler_pass = ProfilerPass::new();
    profiler_pass.process(&mut container).unwrap();

    assert_eq!(
        Value::Array(php_array!["my_collector_service" => php_array!["my_collector", "foo"]]),
        container.get_parameter("data_collector.templates").unwrap()
    );

    // grab the method calls off of the "profiler" definition
    let method_calls = profiler_definition.method_calls();
    assert_eq!(1, method_calls.len());
    let first = method_calls.values().next().unwrap().as_array().unwrap();
    assert_eq!(
        Some(&Value::from("add")),
        first.values().next(),
        "grab the method part of the first call"
    );
}

#[test]
fn testValidCollectorWithTemplateUsingAutoconfigure() {
    for data_collector in [
        "TemplateAwareDataCollector@anonymous",
        "AbstractDataCollector@anonymous",
    ] {
        let mut container = container();
        let profiler_definition = container
            .register("profiler", Some("ProfilerClass"))
            .unwrap();

        container
            .register_for_autoconfiguration(DATA_COLLECTOR_INTERFACE)
            .add_tag("data_collector", PhpArray::new());
        container
            .register("mydatacollector", Some(data_collector))
            .unwrap()
            .set_autoconfigured(true);

        ResolveInstanceofConditionalsPass::new()
            .process(&mut container)
            .unwrap();
        ProfilerPass::new().process(&mut container).unwrap();

        let id_for_template = data_collector;
        assert_eq!(
            Value::Array(php_array!["mydatacollector" => php_array![id_for_template, "foo"]]),
            container.get_parameter("data_collector.templates").unwrap(),
            "{data_collector}"
        );

        // grab the method calls off of the "profiler" definition
        let method_calls = profiler_definition.method_calls();
        assert_eq!(1, method_calls.len());
        let first = method_calls.values().next().unwrap().as_array().unwrap();
        assert_eq!(Some(&Value::from("add")), first.values().next());

        ResolveChildDefinitionsPass::new()
            .process(&mut container)
            .unwrap();
        // getName() returns static::class.
        let service = container
            .get("mydatacollector", InvalidBehavior::Exception)
            .unwrap()
            .unwrap();
        assert_eq!(id_for_template, service.value_name(), "{data_collector}");
    }
}
