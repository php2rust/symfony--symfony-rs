//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\Compiler\TwigLoaderPassTest.php.
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/Compiler/TwigLoaderPassTest.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, ErrorKind, Reference};
use symfony_twig_bundle::dependency_injection::compiler::TwigLoaderPass;

/// `setUp()`: the builder, the chain loader and the pass.
fn set_up() -> (ContainerBuilder, Definition, TwigLoaderPass) {
    let mut builder = ContainerBuilder::new();
    builder.register("twig", None).unwrap();
    let chain_loader = Definition::new(Some("loader"), PhpArray::new());
    (builder, chain_loader, TwigLoaderPass::new())
}

/// `[$calls[$i][0], (string) $calls[$i][1][0]]`.
fn call(definition: &Definition, i: i64) -> (String, String) {
    let calls = definition.method_calls();
    let call = calls.get(&Key::Int(i)).and_then(Value::as_array).unwrap();
    let method = call
        .get(&Key::Int(0))
        .and_then(Value::as_string)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let reference = call
        .get(&Key::Int(1))
        .and_then(Value::as_array)
        .and_then(|a| a.get(&Key::Int(0)))
        .and_then(Reference::from_value)
        .unwrap()
        .to_string();
    (method, reference)
}

#[test]
fn testMapperPassWithOneTaggedLoader() {
    let (mut builder, _, mut pass) = set_up();
    builder
        .register("test_loader_1", None)
        .unwrap()
        .add_tag("twig.loader", PhpArray::new());

    pass.process(&mut builder).unwrap();

    assert_eq!(
        "test_loader_1",
        builder.get_alias("twig.loader").unwrap().to_string()
    );
}

#[test]
fn testMapperPassWithTwoTaggedLoaders() {
    let (mut builder, chain_loader, mut pass) = set_up();
    builder
        .set_definition("twig.loader.chain", chain_loader.clone())
        .unwrap();
    builder
        .register("test_loader_1", None)
        .unwrap()
        .add_tag("twig.loader", PhpArray::new());
    builder
        .register("test_loader_2", None)
        .unwrap()
        .add_tag("twig.loader", PhpArray::new());

    pass.process(&mut builder).unwrap();

    assert_eq!(
        "twig.loader.chain",
        builder.get_alias("twig.loader").unwrap().to_string()
    );
    assert_eq!(2, chain_loader.method_calls().len());
    let (method0, reference0) = call(&chain_loader, 0);
    let (method1, reference1) = call(&chain_loader, 1);
    assert_eq!("addLoader", method0);
    assert_eq!("addLoader", method1);
    assert_eq!("test_loader_1", reference0);
    assert_eq!("test_loader_2", reference1);
}

#[test]
fn testMapperPassWithTwoTaggedLoadersWithPriority() {
    let (mut builder, chain_loader, mut pass) = set_up();
    builder
        .set_definition("twig.loader.chain", chain_loader.clone())
        .unwrap();
    builder
        .register("test_loader_1", None)
        .unwrap()
        .add_tag("twig.loader", php_array!["priority" => 100]);
    builder
        .register("test_loader_2", None)
        .unwrap()
        .add_tag("twig.loader", php_array!["priority" => 200]);

    pass.process(&mut builder).unwrap();

    assert_eq!(
        "twig.loader.chain",
        builder.get_alias("twig.loader").unwrap().to_string()
    );
    assert_eq!(2, chain_loader.method_calls().len());
    let (method0, reference0) = call(&chain_loader, 0);
    let (method1, reference1) = call(&chain_loader, 1);
    assert_eq!("addLoader", method0);
    assert_eq!("addLoader", method1);
    assert_eq!("test_loader_2", reference0);
    assert_eq!("test_loader_1", reference1);
}

#[test]
fn testMapperPassWithZeroTaggedLoaders() {
    let (mut builder, _, mut pass) = set_up();
    let error = pass.process(&mut builder).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::Logic),
        "a LogicException: {error:?}"
    );
}
