//! Port of Symfony\Component\Translation\Tests\DependencyInjection\TranslationPathsPassTest.php.
//!
//! The fixture classes are class metadata with upstream's fixture files
//! (`getFileName()`).
//!
//! Upstream: symfony/translation Tests/DependencyInjection/TranslationPathsPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::dependency_injection::TranslatorPathsPass;
use rstest::{fixture, rstest};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const FIXTURES: &str = "Symfony\\Component\\Translation\\Tests\\DependencyInjection\\Fixtures\\";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

/// Upstream's `Tests/DependencyInjection/Fixtures`.
const FIXTURE_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/translation/Tests/DependencyInjection/Fixtures"
);

fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

fn closure(id: &str) -> Value {
    ServiceClosureArgument::new(reference(id)).to_value()
}

/// A container whose class registry has the fixture classes.
#[fixture]
fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    for name in [
        "ControllerArguments",
        "ServiceArguments",
        "ServiceMethodCalls",
        "ServiceProperties",
        "ServiceSubscriber",
    ] {
        let mut class = ClassMetadata::class(&fixture(name));
        class.file = Some(format!("{FIXTURE_DIR}/{name}.php"));
        registry.add_class(class);
    }
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// The files of the classes that use the translator, in upstream's order.
fn expected_paths(container: &mut ContainerBuilder) -> Value {
    let mut expected_paths = Vec::new();
    for name in [
        "ServiceArguments",
        "ServiceProperties",
        "ServiceMethodCalls",
        "ControllerArguments",
        "ServiceSubscriber",
    ] {
        let file = container
            .get_reflection_class(Some(&fixture(name)), true)
            .unwrap()
            .expect("the class")
            .file
            .clone()
            .expect("its file");
        expected_paths.push(Value::from(file));
    }
    Value::Array(PhpArray::list(expected_paths))
}

#[rstest]
fn testProcess(mut container: ContainerBuilder) {
    container.register("translator", None).unwrap();
    let debug_command = container
        .register("console.command.translation_debug", None)
        .unwrap();
    debug_command.set_arguments(PhpArray::list([
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Array(PhpArray::new()),
        Value::Array(PhpArray::new()),
    ]));
    let update_command = container
        .register("console.command.translation_extract", None)
        .unwrap();
    update_command.set_arguments(PhpArray::list([
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Array(PhpArray::new()),
        Value::Array(PhpArray::new()),
    ]));
    let controller_arguments = fixture("ControllerArguments");
    container
        .register(&controller_arguments, Some(&controller_arguments))
        .unwrap()
        .add_tag("controller.service_arguments", PhpArray::new());
    let service_arguments = fixture("ServiceArguments");
    container
        .register(&service_arguments, Some(&service_arguments))
        .unwrap()
        .set_arguments(PhpArray::list([reference("translator")]));
    let service_properties = fixture("ServiceProperties");
    container
        .register(&service_properties, Some(&service_properties))
        .unwrap()
        .set_properties(PhpArray::list([reference("translator")]));
    let service_method_calls = fixture("ServiceMethodCalls");
    container
        .register(&service_method_calls, Some(&service_method_calls))
        .unwrap()
        .set_method_calls(&PhpArray::list([Value::Array(PhpArray::list([
            Value::from("setTranslator"),
            Value::Array(PhpArray::list([reference("translator")])),
        ]))]))
        .unwrap();
    container
        .register("service_rc", None)
        .unwrap()
        .set_arguments(PhpArray::list([
            Definition::default().to_value(),
            reference(&service_method_calls),
        ]));
    let service_locator1 = container
        .register(".service_locator.foo", Some(SERVICE_LOCATOR))
        .unwrap();
    service_locator1.set_arguments(PhpArray::list([closure("translator")]));
    let service_locator2 = Definition::new(Some(SERVICE_LOCATOR), PhpArray::new());
    service_locator2.set_arguments(PhpArray::list([
        Value::from(fixture("ServiceSubscriber")),
        reference("service_container"),
    ]));
    service_locator2.set_factory(Value::Array(PhpArray::list([
        service_locator1.to_value(),
        Value::from("withContext"),
    ])));
    container
        .register("service_subscriber", Some(&fixture("ServiceSubscriber")))
        .unwrap()
        .set_arguments(PhpArray::list([service_locator2.to_value()]));
    let mut locators = PhpArray::new();
    for key in [
        format!("{controller_arguments}::index"),
        format!("{controller_arguments}::__invoke"),
        controller_arguments.clone(),
    ] {
        locators.insert(key.as_str(), closure(".service_locator.foo"));
    }
    container
        .register(".service_locator.bar", Some(SERVICE_LOCATOR))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(locators)]));
    container
        .register("argument_resolver.service", None)
        .unwrap()
        .set_arguments(PhpArray::list([reference(".service_locator.bar")]));

    let mut pass = TranslatorPathsPass::new();
    pass.process(&mut container).unwrap();

    let expected_paths = expected_paths(&mut container);

    assert!(expected_paths.identical(&debug_command.argument(7).unwrap()));
    assert!(expected_paths.identical(&update_command.argument(8).unwrap()));
}
