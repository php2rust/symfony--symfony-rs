//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\Compiler\ExtensionPassTest.php.
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/Compiler/ExtensionPassTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition};
use symfony_twig_bundle::dependency_injection::compiler::ExtensionPass;

const APP_VARIABLE: &str = "Symfony\\Bridge\\Twig\\AppVariable";
const FILESYSTEM_LOADER: &str = "Twig\\Loader\\FilesystemLoader";
const TEMPLATE_ITERATOR: &str = "Symfony\\Bundle\\TwigBundle\\TemplateIterator";
const FORM_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\FormExtension";

/// The classes upstream's test run has (the bundle's dev dependencies).
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(FORM_EXTENSION)
            .with_file("/app/vendor/symfony/twig-bridge/Extension/FormExtension.php"),
    );
    for class in [
        "Symfony\\Component\\Yaml\\Yaml",
        "Symfony\\Component\\Stopwatch\\Stopwatch",
        "Symfony\\Component\\ExpressionLanguage\\Expression",
    ] {
        registry.add_class(ClassMetadata::class(class));
    }
    Arc::new(registry)
}

#[test]
fn testProcessDoesNotDropExistingFileLoaderMethodCalls() {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    container
        .set_parameter("kernel.debug", Value::Bool(false))
        .unwrap();

    container
        .register("twig.app_variable", Some(APP_VARIABLE))
        .unwrap();
    container.register("twig.extension.yaml", None).unwrap();
    container
        .register("twig.extension.debug.stopwatch", None)
        .unwrap();
    container
        .register("twig.extension.expression", None)
        .unwrap();

    let native_twig_loader = Definition::new(Some(FILESYSTEM_LOADER), PhpArray::new());
    native_twig_loader
        .add_method_call("addPath", PhpArray::new(), false)
        .unwrap();
    container
        .set_definition("twig.loader.native_filesystem", native_twig_loader.clone())
        .unwrap();

    let template_iterator = Definition::new(
        Some(TEMPLATE_ITERATOR),
        PhpArray::list([Value::Null, Value::Null, Value::Null]),
    );
    container
        .set_definition("twig.template_iterator", template_iterator)
        .unwrap();

    let mut extension_pass = ExtensionPass::new();
    extension_pass.process(&mut container).unwrap();

    assert_eq!(1, native_twig_loader.method_calls().len());
}
