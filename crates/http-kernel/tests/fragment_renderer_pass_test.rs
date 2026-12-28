//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\FragmentRendererPassTest.php.
//! `RendererService` and `Definition` are class metadata.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/FragmentRendererPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_http_kernel::dependency_injection::FragmentRendererPass;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, ErrorKind, Reference};

const FRAGMENT_RENDERER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\FragmentRendererInterface";
const RENDERER_SERVICE: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\DependencyInjection\\RendererService";
const DEFINITION: &str = "Symfony\\Component\\DependencyInjection\\Definition";

fn builder() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(FRAGMENT_RENDERER_INTERFACE));
    registry.add_class(
        ClassMetadata::class(RENDERER_SERVICE).with_interfaces(&[FRAGMENT_RENDERER_INTERFACE]),
    );
    registry.add_class(ClassMetadata::class(DEFINITION));
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(registry));
    builder
}

/// Tests that content rendering not implementing `FragmentRendererInterface`
/// triggers an exception.
#[test]
fn testContentRendererWithoutInterface() {
    let mut builder = builder();
    builder.register("fragment.handler", None).unwrap();
    builder
        .register("my_content_renderer", Some(DEFINITION))
        .unwrap()
        .add_tag("kernel.fragment_renderer", php_array!["alias" => "foo"]);

    let e = FragmentRendererPass::new()
        .process(&mut builder)
        .unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
}

#[test]
fn testValidContentRenderer() {
    let mut builder = builder();
    let fragment_handler_definition = builder.register("fragment.handler", None).unwrap();
    fragment_handler_definition.add_argument(Value::Null);
    builder
        .register("my_content_renderer", Some(RENDERER_SERVICE))
        .unwrap()
        .add_tag("kernel.fragment_renderer", php_array!["alias" => "foo"]);

    FragmentRendererPass::new().process(&mut builder).unwrap();

    let id = Reference::from_value(&fragment_handler_definition.argument(0).unwrap())
        .unwrap()
        .to_string();
    let service_locator_definition = builder.get_definition(&id).unwrap();
    assert_eq!(
        Some("Symfony\\Component\\DependencyInjection\\ServiceLocator".to_string()),
        service_locator_definition.class()
    );
    let expected = php_array![
        "foo" => ServiceClosureArgument::new(Value::from(Reference::new("my_content_renderer"))).to_value(),
    ];
    assert!(phpunit_equals(
        &Value::Array(expected),
        &service_locator_definition.argument(0).unwrap()
    ));
}
