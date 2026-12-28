//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\Compiler\TwigEnvironmentPassTest.php.
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/Compiler/TwigEnvironmentPassTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::dependency_injection::compiler::TwigEnvironmentPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const FORM_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\FormExtension";

/// `$calls[$i]` as `[method, arguments]`.
fn call(definition: &Definition, i: i64) -> (String, PhpArray) {
    let calls = definition.method_calls();
    let call = calls.get(&Key::Int(i)).and_then(Value::as_array).unwrap();
    let method = call
        .get(&Key::Int(0))
        .and_then(Value::as_string)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let arguments = call
        .get(&Key::Int(1))
        .and_then(Value::as_array)
        .cloned()
        .unwrap();
    (method, arguments)
}

/// `$arguments[0]`, the reference.
fn first_reference(arguments: &PhpArray) -> Reference {
    let value = arguments.get(&Key::Int(0)).unwrap();
    Reference::from_value(value)
        .expect("an instance of Reference")
        .clone()
}

#[test]
fn testPassWithTwoExtensionsWithPriority() {
    let twig_definition = Definition::new(Some("twig"), PhpArray::new());
    twig_definition.set_public(true);
    let mut builder = ContainerBuilder::new();
    builder
        .set_definition("twig", twig_definition.clone())
        .unwrap();
    let mut pass = TwigEnvironmentPass::new();

    let definition = Definition::new(Some("test_extension_1"), PhpArray::new());
    definition.add_tag("twig.extension", php_array!["priority" => 100]);
    builder
        .set_definition("test_extension_1", definition)
        .unwrap();
    let definition = Definition::new(Some("test_extension_2"), PhpArray::new());
    definition.add_tag("twig.extension", php_array!["priority" => 200]);
    builder
        .set_definition("test_extension_2", definition)
        .unwrap();

    pass.process(&mut builder).unwrap();
    assert_eq!(2, twig_definition.method_calls().len());
    let (method0, arguments0) = call(&twig_definition, 0);
    let (method1, arguments1) = call(&twig_definition, 1);
    assert_eq!("addExtension", method0);
    assert_eq!("addExtension", method1);
    assert_eq!("test_extension_2", first_reference(&arguments0).to_string());
    assert_eq!("test_extension_1", first_reference(&arguments1).to_string());
}

#[test]
fn testTwigBridgeExtensionsAreRegisteredFirst() {
    let mut container = ContainerBuilder::new();
    let twig_definition = container.register("twig", None).unwrap();
    container
        .register("other_extension", Some("Foo\\Bar"))
        .unwrap()
        .add_tag("twig.extension", PhpArray::new());
    container
        .register("twig_bridge_extension", Some(FORM_EXTENSION))
        .unwrap()
        .add_tag("twig.extension", PhpArray::new());

    let mut twig_environment_pass = TwigEnvironmentPass::new();
    twig_environment_pass.process(&mut container).unwrap();

    assert_eq!(2, twig_definition.method_calls().len());

    let (_, arguments) = call(&twig_definition, 0);
    let twig_bridge_extension_reference = first_reference(&arguments);
    assert_eq!(
        "twig_bridge_extension",
        twig_bridge_extension_reference.to_string()
    );

    let (_, arguments) = call(&twig_definition, 1);
    let other_extension_reference = first_reference(&arguments);
    assert_eq!("other_extension", other_extension_reference.to_string());
}
