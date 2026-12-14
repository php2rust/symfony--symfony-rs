//! Upstream: symfony/object-mapper Tests/DependencyInjection/ReverseMappingPassTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition};
use symfony_object_mapper::dependency_injection::ReverseMappingPass;

use crate::declared::fixture;

#[test]
fn testProcessAcceptsAbstractResources() {
    let mut container = ContainerBuilder::new();

    let factory = Definition::new(None, PhpArray::new());
    factory.set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]));
    container
        .set_definition(
            "object_mapper.metadata_factory.reverse_class",
            factory.clone(),
        )
        .unwrap();

    let quote = fixture("ClassMap\\Quote");
    let view = fixture("ClassMap\\QuoteRequestView");
    let definition = Definition::new(Some(&view), PhpArray::new());
    definition.set_abstract(true);
    definition.add_resource_tag(
        "object_mapper.map",
        php_array!["source" => quote.as_str(), "target" => view.as_str()],
    );
    container.set_definition(&view, definition).unwrap();

    ReverseMappingPass::new().process(&mut container).unwrap();

    let mut expected = PhpArray::new();
    expected.insert(
        quote.as_str(),
        Value::Array(PhpArray::list([Value::string(view.as_str())])),
    );
    assert!(
        Value::Array(expected).identical(&factory.argument(1).unwrap()),
        "{:?}",
        factory.argument(1)
    );
}
