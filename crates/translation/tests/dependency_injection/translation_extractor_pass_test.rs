//! Port of Symfony\Component\Translation\Tests\DependencyInjection\TranslationExtractorPassTest.php.
//!
//! Upstream: symfony/translation Tests/DependencyInjection/TranslationExtractorPassTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::dependency_injection::TranslationExtractorPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};

/// `[['addExtractor', [$alias, new Reference($id)]]]`.
fn add_extractor(alias: &str, id: &str) -> Value {
    Value::Array(PhpArray::list([Value::Array(PhpArray::list([
        Value::from("addExtractor"),
        Value::Array(PhpArray::list([
            Value::from(alias),
            Value::from(Reference::new(id)),
        ])),
    ]))]))
}

#[test]
fn testProcess() {
    let mut container = ContainerBuilder::new();
    let extractor_definition = container.register("translation.extractor", None).unwrap();
    container
        .register("foo.id", None)
        .unwrap()
        .add_tag("translation.extractor", php_array!["alias" => "bar.alias"]);

    TranslationExtractorPass.process(&mut container).unwrap();

    assert!(loose_equals(
        &add_extractor("bar.alias", "foo.id"),
        &Value::Array(extractor_definition.method_calls())
    ));
}

#[test]
fn testProcessNoDefinitionFound() {
    let mut container = ContainerBuilder::new();

    let definitions_before = container.get_definitions().len();
    let aliases_before = container.get_aliases().len();

    TranslationExtractorPass.process(&mut container).unwrap();

    // the container is untouched (i.e. no new definitions or aliases)
    assert_eq!(definitions_before, container.get_definitions().len());
    assert_eq!(aliases_before, container.get_aliases().len());
}

#[test]
fn testProcessMissingAlias() {
    let mut container = ContainerBuilder::new();
    let extractor_definition = container.register("translation.extractor", None).unwrap();
    container
        .register("foo.id", None)
        .unwrap()
        .add_tag("translation.extractor", PhpArray::new());

    TranslationExtractorPass.process(&mut container).unwrap();

    assert!(loose_equals(
        &add_extractor("foo.id", "foo.id"),
        &Value::Array(extractor_definition.method_calls())
    ));
}
