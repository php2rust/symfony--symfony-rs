//! Tests/LazyProxy/PhpDumper/LazyServiceDumperTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's.
//!
//! Where upstream reads the PHP text of `getProxyCode()`, the test reads
//! the proxy class it declares ([`ProxyCode`]): "contains `function
//! get(`" is "has the method `get`", and empty text is `None`. The proxy
//! class names were recorded from PHP 8.4. The `getProxyFactoryCode()`
//! check of testFactoryWithLeadingBackslashClass is left out: it reads
//! PHP text only, which the Rust emitter replaces (owner, December 16).
//!
//! Upstream: symfony/dependency-injection Tests/LazyProxy/PhpDumper/LazyServiceDumperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata,
};
use php2rs_rustfony_dependency_injection::definition::Definition;
use php2rs_rustfony_dependency_injection::exception::ErrorKind;
use php2rs_rustfony_dependency_injection::lazy_proxy::{
    DumperInterface, LazyServiceDumper, ProxyKind,
};
use rstest::{fixture, rstest};

const CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";
const TEST_CONTAINER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\LazyProxy\\PhpDumper\\TestContainer";
const LAZY_PROXIED_SERVICE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\LazyProxy\\PhpDumper\\LazyProxiedService";
const ABSTRACT_SAY_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\AbstractSayClass";
const READ_ONLY_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\ReadOnlyClass";

/// The classes of the test file and its fixtures.
pub fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::interface(CONTAINER_INTERFACE)
            .with_method(MethodMetadata::public("get"))
            .with_method(MethodMetadata::public("has")),
    );
    let mut test_container = ClassMetadata::class(TEST_CONTAINER)
        .with_interfaces(&[CONTAINER_INTERFACE])
        .with_method(MethodMetadata::public("has"))
        .with_method(MethodMetadata::public("get"));
    test_container.is_final = true;
    registry.add_class(test_container);
    registry.add_class(
        ClassMetadata::class(LAZY_PROXIED_SERVICE)
            .with_method(MethodMetadata::public("create").with_static(true)),
    );
    registry.add_class(
        ClassMetadata::class(ABSTRACT_SAY_CLASS)
            .with_abstract(true)
            .with_method(MethodMetadata::public("say")),
    );
    registry.add_class(
        ClassMetadata::class(READ_ONLY_CLASS).with_method(MethodMetadata::public("say")),
    );
    Arc::new(registry)
}

#[fixture]
fn dumper() -> LazyServiceDumper {
    LazyServiceDumper::new(classes(), "")
}

fn lazy(class: &str) -> Definition {
    let definition = Definition::new(Some(class), PhpArray::new());
    definition.set_lazy(true);
    definition
}

fn proxy_tag(interface: Option<&str>) -> PhpArray {
    let mut tag = PhpArray::new();
    if let Some(interface) = interface {
        tag.insert("interface", Value::from(interface));
    }
    tag
}

fn proxy_code_error(dumper: &LazyServiceDumper, definition: &Definition) -> (ErrorKind, String) {
    let error = dumper.get_proxy_code(definition, None).unwrap_err();
    (error.kind().clone(), error.message())
}

#[rstest]
fn testProxyInterface(dumper: LazyServiceDumper) {
    let definition = lazy(CONTAINER_INTERFACE);

    assert!(
        dumper
            .is_proxy_candidate(&definition, None)
            .unwrap()
            .is_some()
    );
    let code = dumper.get_proxy_code(&definition, None).unwrap().unwrap();
    assert!(code.methods.iter().any(|m| m == "get"));
    assert_eq!("ContainerInterfaceProxy042cb3a", code.class);
}

#[rstest]
fn testFinalClassInterface(dumper: LazyServiceDumper) {
    let definition = lazy(TEST_CONTAINER);
    definition.add_tag("proxy", proxy_tag(Some(CONTAINER_INTERFACE)));

    assert!(
        dumper
            .is_proxy_candidate(&definition, None)
            .unwrap()
            .is_some()
    );
    let code = dumper.get_proxy_code(&definition, None).unwrap().unwrap();
    assert!(code.methods.iter().any(|m| m == "get"));
    assert_eq!("TestContainerProxy04d1a88", code.class);
}

#[rstest]
fn testAbstractClass(dumper: LazyServiceDumper) {
    let definition = lazy(ABSTRACT_SAY_CLASS);

    assert!(
        dumper
            .is_proxy_candidate(&definition, None)
            .unwrap()
            .is_some()
    );
    let class = dumper.get_proxy_class(&definition, false).unwrap();
    assert_ne!(ABSTRACT_SAY_CLASS, class);
    assert_eq!("AbstractSayClassProxy04835fb", class);
}

#[rstest]
fn testInvalidClass(dumper: LazyServiceDumper) {
    let definition = lazy("stdClass");
    definition.add_tag("proxy", proxy_tag(Some(CONTAINER_INTERFACE)));

    assert!(
        dumper
            .is_proxy_candidate(&definition, None)
            .unwrap()
            .is_some()
    );

    assert_eq!(
        (
            ErrorKind::InvalidArgument,
            "Invalid \"proxy\" tag for service \"stdClass\": class \"stdClass\" doesn't implement \"Psr\\Container\\ContainerInterface\".".to_owned()
        ),
        proxy_code_error(&dumper, &definition)
    );
}

#[rstest]
fn testMissingInterfaceAttribute(dumper: LazyServiceDumper) {
    let definition = lazy(TEST_CONTAINER);
    definition.add_tag("proxy", proxy_tag(None));

    assert_eq!(
        (
            ErrorKind::InvalidArgument,
            "Invalid definition for service \"Symfony\\Component\\DependencyInjection\\Tests\\LazyProxy\\PhpDumper\\TestContainer\": the \"interface\" attribute is missing on a \"proxy\" tag.".to_owned()
        ),
        proxy_code_error(&dumper, &definition)
    );
}

#[rstest]
fn testUnknownInterface(dumper: LazyServiceDumper) {
    let definition = lazy(TEST_CONTAINER);
    definition.add_tag("proxy", proxy_tag(Some("Not\\A\\Real\\Interfase")));

    assert_eq!(
        (
            ErrorKind::InvalidArgument,
            "Invalid \"proxy\" tag for service \"Symfony\\Component\\DependencyInjection\\Tests\\LazyProxy\\PhpDumper\\TestContainer\": \"Not\\A\\Real\\Interfase\" is neither a class nor an interface.".to_owned()
        ),
        proxy_code_error(&dumper, &definition)
    );
}

#[rstest]
fn testSeveralProxyTagsRequireInterfaces(dumper: LazyServiceDumper) {
    let definition = lazy(TEST_CONTAINER);
    definition.add_tag("proxy", proxy_tag(Some(TEST_CONTAINER)));
    definition.add_tag("proxy", proxy_tag(Some(CONTAINER_INTERFACE)));

    assert_eq!(
        (
            ErrorKind::InvalidArgument,
            "Invalid \"proxy\" tag for service \"Symfony\\Component\\DependencyInjection\\Tests\\LazyProxy\\PhpDumper\\TestContainer\": several \"proxy\" tags found but \"Symfony\\Component\\DependencyInjection\\Tests\\LazyProxy\\PhpDumper\\TestContainer\" is not an interface.".to_owned()
        ),
        proxy_code_error(&dumper, &definition)
    );
}

#[rstest]
fn testReadonlyClass(dumper: LazyServiceDumper) {
    let definition = lazy(READ_ONLY_CLASS);

    assert_eq!(
        Some(ProxyKind::Ghost),
        dumper.is_proxy_candidate(&definition, None).unwrap()
    );
    assert_eq!(None, dumper.get_proxy_code(&definition, None).unwrap());
}

#[rstest]
fn testFactoryWithLeadingBackslashClass(dumper: LazyServiceDumper) {
    let definition = lazy(&format!("\\{LAZY_PROXIED_SERVICE}"));
    definition.set_factory(Value::Array(PhpArray::list([
        Value::from(LAZY_PROXIED_SERVICE),
        Value::from("create"),
    ])));

    // getProxyClass() returns the reflection-normalized name, i.e. without the leading backslash
    assert_eq!(
        LAZY_PROXIED_SERVICE,
        dumper.get_proxy_class(&definition, false).unwrap()
    );

    // a leading backslash on the class name must still take the native lazy path:
    // no decorated proxy class is generated...
    assert_eq!(None, dumper.get_proxy_code(&definition, None).unwrap());
}
