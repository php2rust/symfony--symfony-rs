//! Upstream: symfony/object-mapper Tests/DependencyInjection/ReverseMappingPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_object_mapper::dependency_injection::ReverseMappingPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition};

use crate::declared::fixture;

const QUOTE: &str = "ClassMap\\Quote";
const COST: &str = "ClassMap\\Cost";
const QUOTE_VIEW: &str = "ClassMap\\QuoteRequestView";
const COST_VIEW: &str = "ClassMap\\CostRequestView";

/// `registerReverseClassFactory($container)`.
fn register_reverse_class_factory(container: &mut ContainerBuilder) -> Definition {
    let definition = Definition::new(None, PhpArray::new());
    definition.set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]));
    container
        .set_definition(
            "object_mapper.metadata_factory.reverse_class",
            definition.clone(),
        )
        .unwrap();
    definition
}

/// `registerMappedResource($container, $targetClass, $sourceClass,
/// $idSuffix)`.
fn register_mapped_resource(
    container: &mut ContainerBuilder,
    target_class: &str,
    source_class: &str,
    id_suffix: &str,
) -> Definition {
    let (target, source) = (fixture(target_class), fixture(source_class));
    let definition = Definition::new(Some(&target), PhpArray::new());
    definition.add_resource_tag(
        "object_mapper.map",
        php_array!["source" => source.as_str(), "target" => target.as_str()],
    );
    container
        .set_definition(&format!("{target}{id_suffix}"), definition.clone())
        .unwrap();
    definition
}

fn process(container: &mut ContainerBuilder) {
    ReverseMappingPass::new().process(container).unwrap();
}

/// `assertSame([$source => $targets, ...], $factory->getArgument(1))`.
#[track_caller]
fn assert_class_map(expected: &[(&str, &[&str])], factory: &Definition) {
    let mut map = PhpArray::new();
    for (source, targets) in expected {
        let targets = targets.iter().map(|target| Value::string(fixture(target)));
        map.insert(
            fixture(source).as_str(),
            Value::Array(PhpArray::list(targets)),
        );
    }
    let argument = factory.argument(1).unwrap();
    assert!(Value::Array(map).identical(&argument), "{argument:?}");
}

#[test]
fn testProcessWithoutReverseClassDefinition() {
    process(&mut ContainerBuilder::new());
}

#[test]
fn testProcessCollectsTaggedResources() {
    let mut container = ContainerBuilder::new();
    let factory = register_reverse_class_factory(&mut container);
    register_mapped_resource(&mut container, QUOTE_VIEW, QUOTE, "");
    register_mapped_resource(&mut container, COST_VIEW, COST, "");

    process(&mut container);

    assert_class_map(&[(QUOTE, &[QUOTE_VIEW]), (COST, &[COST_VIEW])], &factory);
}

#[test]
fn testProcessCollectsMultipleTargetsPerSourceOnce() {
    let mut container = ContainerBuilder::new();
    let factory = register_reverse_class_factory(&mut container);
    register_mapped_resource(&mut container, QUOTE_VIEW, QUOTE, "");
    register_mapped_resource(&mut container, COST_VIEW, QUOTE, "");
    register_mapped_resource(&mut container, QUOTE_VIEW, QUOTE, "duplicate");

    process(&mut container);

    assert_class_map(&[(QUOTE, &[QUOTE_VIEW, COST_VIEW])], &factory);
}

#[test]
fn testProcessSkipsTagsWithoutSourceOrTarget() {
    let mut container = ContainerBuilder::new();
    let factory = register_reverse_class_factory(&mut container);
    let view = fixture(QUOTE_VIEW);
    let definition = Definition::new(Some(&view), PhpArray::new());
    let source = fixture(QUOTE);
    definition.add_resource_tag("object_mapper.map", php_array!["source" => source.as_str()]);
    container.set_definition(&view, definition).unwrap();

    process(&mut container);

    assert_class_map(&[], &factory);
}

#[test]
fn testProcessAcceptsAbstractResources() {
    let mut container = ContainerBuilder::new();
    let factory = register_reverse_class_factory(&mut container);
    register_mapped_resource(&mut container, QUOTE_VIEW, QUOTE, "").set_abstract(true);

    process(&mut container);

    assert_class_map(&[(QUOTE, &[QUOTE_VIEW])], &factory);
}
