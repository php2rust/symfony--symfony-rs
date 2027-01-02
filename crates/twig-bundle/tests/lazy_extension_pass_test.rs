//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\Compiler\LazyExtensionPassTest.php.
//!
//! The class registry declares the classes that PHP's reflection reads.
//! The ported Twig returns the runtime of an extension registered through
//! `AttributeExtension`, so
//! `testExtensionsDeclaringOnlyAttributeCallablesAreMadeLazyOnOlderTwigVersions`
//! is skipped, as it is upstream with that Twig version.
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/Compiler/LazyExtensionPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::dependency_injection::compiler::LazyExtensionPass;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

const ENVIRONMENT: &str = "Twig\\Environment";
const ABSTRACT_EXTENSION: &str = "Twig\\Extension\\AbstractExtension";
const ATTRIBUTE_EXTENSION: &str = "Twig\\Extension\\AttributeExtension";
const GLOBALS_INTERFACE: &str = "Twig\\Extension\\GlobalsInterface";
const AS_TWIG_FUNCTION: &str = "Twig\\Attribute\\AsTwigFunction";
const TRANSLATION_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension";
const ROUTING_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\RoutingExtension";
const CSRF_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\CsrfExtension";
const IDENTITY_TRANSLATOR: &str = "Symfony\\Component\\Translation\\IdentityTranslator";
const NS: &str = "Symfony\\Bundle\\TwigBundle\\Tests\\DependencyInjection\\Compiler\\";

fn class(name: &str) -> String {
    format!("{NS}{name}")
}

/// A method with `#[AsTwigFunction($name)]`.
fn twig_function(method: &str, name: &str) -> MethodMetadata {
    let mut method = MethodMetadata::public(method);
    method.attributes.push(AttributeMetadata {
        class: AS_TWIG_FUNCTION.to_owned(),
        arguments: php_array![name],
    });
    method
}

fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::interface(GLOBALS_INTERFACE));
    let mut extension = ClassMetadata::class(ABSTRACT_EXTENSION);
    for method in [
        "getTokenParsers",
        "getNodeVisitors",
        "getFilters",
        "getTests",
        "getFunctions",
        "getOperators",
        "getExpressionParsers",
        "getLastModified",
    ] {
        extension = extension.with_method(MethodMetadata::public(method));
    }
    registry.add_class(extension);
    registry.add_class(ClassMetadata::class(ATTRIBUTE_EXTENSION).with_parent(ABSTRACT_EXTENSION));

    let extension = |name: &str| ClassMetadata::class(name).with_parent(ABSTRACT_EXTENSION);
    registry.add_class(
        extension(TRANSLATION_EXTENSION)
            .with_method(MethodMetadata::public("getFilters"))
            .with_method(MethodMetadata::public("getTokenParsers"))
            .with_method(MethodMetadata::public("getNodeVisitors")),
    );
    registry
        .add_class(extension(CSRF_EXTENSION).with_method(MethodMetadata::public("getFunctions")));
    registry.add_class(
        extension(ROUTING_EXTENSION)
            .with_method(MethodMetadata::public("getFunctions"))
            .with_method(twig_function("getPath", "path"))
            .with_method(twig_function("getUrl", "url")),
    );

    registry.add_class(ClassMetadata::class("ArrayObject"));
    registry.add_class(
        ClassMetadata::class(&class("ExtensionWithInternalParent")).with_parent("ArrayObject"),
    );
    registry.add_class(
        extension(&class("ExtensionWithSetter"))
            .with_method(MethodMetadata::public("setDependency")),
    );
    registry.add_class(
        extension(&class("AttributeExtensionWithTokenParsers"))
            .with_method(MethodMetadata::public("getTokenParsers"))
            .with_method(twig_function("foo", "foo")),
    );
    registry.add_class(
        extension(&class("AttributeExtensionWithGlobals"))
            .with_interfaces(&[GLOBALS_INTERFACE])
            .with_method(MethodMetadata::public("getGlobals"))
            .with_method(twig_function("bar", "bar")),
    );
    registry.add_class(
        extension(&class("AttributeOnlyExtension")).with_method(twig_function("baz", "baz")),
    );
    registry.add_class(
        ClassMetadata::class(&class("AttributeExtensionSubclass"))
            .with_parent(ATTRIBUTE_EXTENSION)
            .with_method(twig_function("qux", "qux")),
    );
    Arc::new(registry)
}

/// A builder whose `twig` service adds the extensions `ids`.
fn container(ids: &[&str]) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    let twig = container.register("twig", Some(ENVIRONMENT)).unwrap();
    for id in ids {
        twig.add_method_call("addExtension", php_array![Reference::new(*id)], false)
            .unwrap();
    }
    container
}

/// `$container->register($id, $class)->addArgument(new Reference($argument))`.
fn register(container: &mut ContainerBuilder, id: &str, class: &str, argument: &str) -> Definition {
    let definition = container.register(id, Some(class)).unwrap();
    definition.add_argument(Reference::new(argument));
    definition
}

fn process(container: &mut ContainerBuilder) {
    LazyExtensionPass::new().process(container).unwrap();
}

fn is_lazy(container: &ContainerBuilder, id: &str) -> bool {
    container.get_definition(id).unwrap().is_lazy()
}

/// What `twig` adds, one entry for each `addExtension()` call: the id of a
/// reference, or the class and the arguments of an inline definition.
fn added_extensions(container: &ContainerBuilder) -> Vec<Result<String, (String, PhpArray)>> {
    let twig = container.get_definition("twig").unwrap();
    twig.method_calls()
        .values()
        .map(|call| {
            let call = call.as_array().unwrap();
            assert_eq!(Some(&Value::from("addExtension")), call.get(&Key::Int(0)));
            let arguments = call.get(&Key::Int(1)).and_then(Value::as_array).unwrap();
            assert_eq!(1, arguments.len());
            let argument = arguments.get(&Key::Int(0)).unwrap();
            if let Some(reference) = Reference::from_value(argument) {
                return Ok(reference.id().to_owned());
            }
            let definition = Definition::from_value(argument).unwrap();
            Err((definition.class().unwrap(), definition.arguments()))
        })
        .collect()
}

/// `[['addExtension', [new Definition(AttributeExtension::class, [$class])]]]`.
fn attribute_extension(class: &str) -> Vec<Result<String, (String, PhpArray)>> {
    vec![Err((ATTRIBUTE_EXTENSION.to_owned(), php_array![class]))]
}

#[test]
fn testExtensionsWithDependenciesAreMadeLazy() {
    let mut container = container(&[
        "extension",
        "aliased_extension",
        "inline_dependency",
        "setter_dependency",
    ]);
    container
        .get_definition("twig")
        .unwrap()
        .add_method_call("addGlobal", php_array!["app", Reference::new("app")], false)
        .unwrap();
    register(
        &mut container,
        "extension",
        TRANSLATION_EXTENSION,
        "translator",
    );
    register(
        &mut container,
        "other_extension",
        TRANSLATION_EXTENSION,
        "translator",
    );
    container
        .set_alias("aliased_extension", "other_extension")
        .unwrap();
    container
        .register("inline_dependency", Some(TRANSLATION_EXTENSION))
        .unwrap()
        .add_argument(Definition::new(Some(IDENTITY_TRANSLATOR), PhpArray::new()));
    container
        .register("setter_dependency", Some(&class("ExtensionWithSetter")))
        .unwrap()
        .add_method_call("setDependency", php_array![Reference::new("router")], false)
        .unwrap();
    register(&mut container, "app", "stdClass", "request_stack");

    process(&mut container);

    assert!(is_lazy(&container, "extension"));
    assert!(is_lazy(&container, "other_extension"));
    assert!(is_lazy(&container, "inline_dependency"));
    assert!(is_lazy(&container, "setter_dependency"));
    assert!(!is_lazy(&container, "app"));
}

#[test]
fn testExtensionsWithoutDependenciesAreNotMadeLazy() {
    let mut container = container(&["no_argument", "attribute"]);
    container
        .register("no_argument", Some(CSRF_EXTENSION))
        .unwrap();
    container
        .register("attribute", Some(ATTRIBUTE_EXTENSION))
        .unwrap()
        .add_argument("stdClass");

    process(&mut container);

    assert!(!is_lazy(&container, "no_argument"));
    assert!(!is_lazy(&container, "attribute"));
}

#[test]
fn testExplicitLazinessIsKept() {
    let mut container = container(&["extension"]);
    register(
        &mut container,
        "extension",
        TRANSLATION_EXTENSION,
        "translator",
    )
    .set_lazy(false);

    process(&mut container);

    assert!(!is_lazy(&container, "extension"));
}

#[test]
fn testExtensionsThatCannotBeLazyAreSkipped() {
    let mut container = container(&["factory", "internal_parent", "unknown_class"]);
    register(
        &mut container,
        "factory",
        TRANSLATION_EXTENSION,
        "translator",
    )
    .set_factory(Value::Array(php_array![
        Reference::new("extension_factory"),
        "create"
    ]));
    register(
        &mut container,
        "internal_parent",
        &class("ExtensionWithInternalParent"),
        "router",
    );
    register(&mut container, "unknown_class", "Foo\\Bar", "router");

    process(&mut container);

    assert!(!is_lazy(&container, "factory"));
    assert!(!is_lazy(&container, "internal_parent"));
    assert!(!is_lazy(&container, "unknown_class"));
}

/// Asserts that the extension `$class` is registered as a runtime.
fn assert_registered_as_runtime(class: &str) {
    let mut container = container(&["extension"]);
    register(&mut container, "extension", class, "router");

    process(&mut container);

    assert_eq!(attribute_extension(class), added_extensions(&container));
    let extension = container.get_definition("extension").unwrap();
    assert!(extension.has_tag("twig.runtime"));
    assert!(!extension.is_lazy());
}

#[test]
fn testExtensionsDeclaringOnlyAttributeCallablesAreRegisteredAsRuntimes() {
    assert_registered_as_runtime(ROUTING_EXTENSION);
}

#[test]
fn testExtensionsDeclaringCallablesOnlyWithAttributesAreRegisteredAsRuntimesWithAnyTwigVersion() {
    assert_registered_as_runtime(&class("AttributeOnlyExtension"));
}

#[test]
fn testExtensionsProvidingMoreThanAttributeCallablesAreMadeLazy() {
    let mut container = container(&["token_parsers", "globals"]);
    register(
        &mut container,
        "token_parsers",
        &class("AttributeExtensionWithTokenParsers"),
        "router",
    );
    register(
        &mut container,
        "globals",
        &class("AttributeExtensionWithGlobals"),
        "router",
    );

    process(&mut container);

    let calls = container.get_definition("twig").unwrap().method_calls();
    let attribute_callables = Definition::new(
        Some("Symfony\\Bundle\\TwigBundle\\Extension\\AttributeCallablesExtension"),
        php_array![php_array![
            class("AttributeExtensionWithTokenParsers"),
            class("AttributeExtensionWithGlobals")
        ]],
    );
    let extensions = [
        Value::from(Reference::new("token_parsers")),
        Value::from(Reference::new("globals")),
        attribute_callables.to_value(),
    ];
    assert_eq!(calls.len(), extensions.len());
    for (call, extension) in calls.values().zip(extensions) {
        let expected = Value::from(php_array!["addExtension", php_array![extension]]);
        assert!(
            phpunit_equals(&expected, call),
            "expected {expected:?}, got {call:?}"
        );
    }
    for id in ["token_parsers", "globals"] {
        let definition = container.get_definition(id).unwrap();
        assert!(definition.is_lazy(), "{id}");
        assert!(definition.has_tag("twig.runtime"), "{id}");
    }
}

#[test]
fn testSubclassesOfAttributeExtensionAreRegisteredAsRuntimes() {
    assert_registered_as_runtime(&class("AttributeExtensionSubclass"));
}
