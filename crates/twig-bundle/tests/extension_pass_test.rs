//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\Compiler\ExtensionPassTest.php.
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/Compiler/ExtensionPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::dependency_injection::compiler::ExtensionPass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition};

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

#[test]
fn testProcessAddsTheBridgePathsWithoutRuntimeCheck() {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    container
        .set_parameter("kernel.debug", Value::Bool(false))
        .unwrap();

    container
        .register("twig.app_variable", Some(APP_VARIABLE))
        .unwrap();
    for id in [
        "twig.extension.yaml",
        "twig.extension.debug.stopwatch",
        "twig.extension.expression",
        "twig.extension.form",
        "form.extension",
        "mailer",
    ] {
        container.register(id, None).unwrap();
    }

    let native_twig_loader = Definition::new(Some(FILESYSTEM_LOADER), PhpArray::new());
    container
        .set_definition("twig.loader.native_filesystem", native_twig_loader.clone())
        .unwrap();
    let template_iterator = Definition::new(
        Some(TEMPLATE_ITERATOR),
        php_array![
            Value::Null,
            PhpArray::new(),
            Value::Null,
            PhpArray::new(),
            Value::Null,
            PhpArray::new()
        ],
    );
    container
        .set_definition("twig.template_iterator", template_iterator.clone())
        .unwrap();

    ExtensionPass::new().process(&mut container).unwrap();

    let view_dir = "/app/vendor/symfony/twig-bridge/Resources/views";
    let add_path = |dir: &str, namespace: &str| {
        php_array![
            "addPath",
            php_array![format!("{view_dir}/{dir}"), namespace, false]
        ]
    };
    assert_eq!(
        php_array![
            add_path("Email", "email"),
            add_path("Email", "!email"),
            add_path("Form", "__main__")
        ],
        native_twig_loader.method_calls()
    );
    assert_eq!(
        Value::from(format!("{view_dir}/Form")),
        template_iterator.argument(4).unwrap()
    );
    // assertDirectoryExists(): in the bridge's package as Symfony
    // releases it. The bridge's crate has the Form templates only.
    let bridge = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/twig-bridge/Resources/views"
    );
    if !std::path::Path::new(bridge).is_dir() {
        eprintln!("skipped the directories: upstream/ is not fetched");
        return;
    }
    for dir in ["Email", "Form"] {
        assert!(std::path::Path::new(bridge).join(dir).is_dir(), "{dir}");
    }
}
