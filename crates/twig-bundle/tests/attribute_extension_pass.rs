//! `AttributeExtensionPass` on the container side of upstream's
//! `Tests/Functional/AttributeExtensionTest.php`: `TwigExtension` loaded,
//! the test's classes registered and autoconfigured, the container
//! compiled with the pass (as `TwigBundle::build()` adds it). The kernel
//! boot and the Twig environment the functional test then uses are not
//! ported; the classes are their metadata.
//!
//! Upstream: symfony/twig-bundle Tests/Functional/AttributeExtensionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::dependency_injection::TwigExtension;
use php2rs_rustfony_twig_bundle::dependency_injection::compiler::AttributeExtensionPass;
use php2rs_rustfony_twig_bundle::register_classes;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerBuilder, ParameterBag};

const STATIC_EXTENSION: &str =
    "Symfony\\Bundle\\TwigBundle\\Tests\\Functional\\StaticExtensionWithAttributes";
const RUNTIME_EXTENSION: &str =
    "Symfony\\Bundle\\TwigBundle\\Tests\\Functional\\RuntimeExtensionWithAttributes";
const EXTENSION_CLASS: &str =
    "Symfony\\Bundle\\TwigBundle\\Tests\\Functional\\ExtensionClassWithAttributes";
const AS_TWIG_FILTER: &str = "Twig\\Attribute\\AsTwigFilter";
const AS_TWIG_FUNCTION: &str = "Twig\\Attribute\\AsTwigFunction";
const AS_TWIG_TEST: &str = "Twig\\Attribute\\AsTwigTest";
const ABSTRACT_EXTENSION: &str = "Twig\\Extension\\AbstractExtension";
const EXTENSION_INTERFACE: &str = "Twig\\Extension\\ExtensionInterface";

/// A public method with attributes, each named `$name`.
fn method(name: &str, is_static: bool, attributes: &[(&str, &str)]) -> MethodMetadata {
    MethodMetadata {
        is_static,
        attributes: attributes
            .iter()
            .map(|&(class, argument)| AttributeMetadata {
                class: class.to_owned(),
                arguments: PhpArray::list([Value::from(argument)]),
            })
            .collect(),
        ..MethodMetadata::public(name)
    }
}

fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    for attribute in [AS_TWIG_FILTER, AS_TWIG_FUNCTION, AS_TWIG_TEST] {
        registry.add_class(ClassMetadata::class(attribute));
    }
    registry.add_class(ClassMetadata::interface(EXTENSION_INTERFACE));
    registry.add_class(
        ClassMetadata::class(ABSTRACT_EXTENSION)
            .with_abstract(true)
            .with_interfaces(&[EXTENSION_INTERFACE]),
    );
    registry.add_class(
        ClassMetadata::class(STATIC_EXTENSION)
            .with_method(method("fooFilter", true, &[(AS_TWIG_FILTER, "foo")]))
            .with_method(method("fooFunction", true, &[(AS_TWIG_FUNCTION, "foo")]))
            .with_method(method("fooTest", true, &[(AS_TWIG_TEST, "foo")])),
    );
    registry.add_class(ClassMetadata::class(RUNTIME_EXTENSION).with_method(method(
        "prefix",
        false,
        &[
            (AS_TWIG_FILTER, "prefix_foo"),
            (AS_TWIG_FUNCTION, "prefix_foo"),
        ],
    )));
    registry.add_class(
        ClassMetadata::class(EXTENSION_CLASS)
            .with_parent(ABSTRACT_EXTENSION)
            .with_method(method("funFilter", false, &[(AS_TWIG_FILTER, "fun")])),
    );
    register_classes(&mut registry);
    Arc::new(registry)
}

/// The kernel's container: `TwigExtension` loaded, the services
/// registered and autoconfigured, compiled with `AttributeExtensionPass`.
fn boot(services: &[&str]) -> symfony_dependency_injection::Result<ContainerBuilder> {
    symfony_config::composer::set_installed_versions([("symfony/twig-bundle", Some("8.2.3.0"))]);
    let parameters = php_array![
        "kernel.cache_dir" => "/var/cache",
        "kernel.build_dir" => "/var/cache",
        "kernel.project_dir" => "/project",
        "kernel.charset" => "UTF-8",
        "kernel.debug" => true,
        "kernel.bundles_metadata" => PhpArray::new(),
    ];
    let mut container = ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters)?);
    container.set_class_registry(classes());
    TwigExtension::new().load(&[PhpArray::new().into()], &mut container)?;
    for &service in services {
        container
            .register(service, Some(service))?
            .set_autoconfigured(true);
    }
    container.add_compiler_pass(
        Pass::new(AttributeExtensionPass::new()),
        PassType::BeforeOptimization,
        0,
    )?;
    let config = container.get_compiler_pass_config();
    config.set_optimization_passes(Vec::new());
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());
    container.compile(false)?;
    Ok(container)
}

fn tag_names(container: &ContainerBuilder, id: &str) -> Vec<String> {
    container
        .get_definition(id)
        .expect("definition")
        .tags()
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect()
}

#[test]
fn attribute_extensions_are_registered_for_tagged_services() {
    let container = boot(&[STATIC_EXTENSION, RUNTIME_EXTENSION]).expect("boot");

    // Static methods: an attribute extension, not a runtime.
    assert_eq!(
        vec!["twig.attribute_extension".to_owned()],
        tag_names(&container, STATIC_EXTENSION)
    );
    // A non-static method: also a runtime.
    assert_eq!(
        vec![
            "twig.attribute_extension".to_owned(),
            "twig.runtime".to_owned()
        ],
        tag_names(&container, RUNTIME_EXTENSION)
    );

    for class in [STATIC_EXTENSION, RUNTIME_EXTENSION] {
        let extension = container
            .get_definition(&format!(".twig.extension.{class}"))
            .expect("the attribute extension");
        assert_eq!(
            Some("Twig\\Extension\\AttributeExtension".to_owned()),
            extension.class()
        );
        assert_eq!(
            Value::Array(PhpArray::list([Value::from(class)])),
            Value::Array(extension.arguments())
        );
        assert!(extension.tags().contains_key(&Key::from("twig.extension")));
    }
}

/// Since 8.2 an extension class may have the attributes: it is only
/// tagged as a runtime, its interface gives it the extension's tag.
#[test]
fn an_extension_class_with_attributes_is_not_an_attribute_extension() {
    let container = boot(&[EXTENSION_CLASS]).expect("boot");

    assert_eq!(
        vec!["twig.runtime".to_owned(), "twig.extension".to_owned()],
        tag_names(&container, EXTENSION_CLASS)
    );
    assert!(!container.has_definition(&format!(".twig.extension.{EXTENSION_CLASS}")));
}
