//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\DefaultCachePoolsPassTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/DefaultCachePoolsPassTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_framework_bundle::dependency_injection::compiler::DefaultCachePoolsPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::ErrorKind;
use symfony_dependency_injection::{ContainerBuilder, Reference};

use super::{none, register};

const ABSTRACT_SESSION_HANDLER: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\AbstractSessionHandler";

fn session_handler(container: &mut ContainerBuilder) {
    register(
        container,
        "session.abstract_handler",
        Some(ABSTRACT_SESSION_HANDLER),
    )
    .set_arguments(php_array!["redis://localhost", none()]);
}

fn handler_dsn(container: &ContainerBuilder) -> Value {
    container
        .get_definition("session.abstract_handler")
        .unwrap()
        .argument(0)
        .unwrap()
}

#[test]
fn testTheSessionHandlerReusesTheConnectionOfACachePool() {
    let mut container = ContainerBuilder::new();
    session_handler(&mut container);
    let id = format!(
        ".cache_connection.{}",
        ContainerBuilder::hash(&Value::from("redis://localhost"))
    );
    register(&mut container, &id, Some("stdClass"));

    DefaultCachePoolsPass::new()
        .process(&mut container)
        .unwrap();

    let dsn = handler_dsn(&container);
    assert_eq!(id, Reference::from_value(&dsn).unwrap().id());
}

#[test]
fn testTheSessionHandlerKeepsItsDsnWhenNoCachePoolSharesIt() {
    let mut container = ContainerBuilder::new();
    session_handler(&mut container);

    DefaultCachePoolsPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(Value::from("redis://localhost"), handler_dsn(&container));
}

fn claim_check_container(
    attributes: php2rs_compatibility_tools::value::PhpArray,
) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    register(&mut container, "app.claim_check_pool", None).add_tag("cache.pool", attributes);
    container
        .set_parameter(
            ".messenger.claim_check_pools",
            php_array!["app.claim_check_pool" => "async"],
        )
        .unwrap();
    container
}

#[test]
fn testAClaimCheckPoolMustDefineADefaultLifetime() {
    let mut container = claim_check_container(none());

    let error = DefaultCachePoolsPass::new()
        .process(&mut container)
        .unwrap_err();

    assert!(error.is(&ErrorKind::Logic));
    assert_eq!(
        "The cache pool \"app.claim_check_pool\" used by Messenger transport \"async\" for claim checks must define a \"default_lifetime\".",
        error.message()
    );
}

#[test]
fn testAClaimCheckPoolWithADefaultLifetimeIsAccepted() {
    let mut container = claim_check_container(php_array!["default_lifetime" => 600]);

    DefaultCachePoolsPass::new()
        .process(&mut container)
        .unwrap();

    assert!(!container.has_parameter(".messenger.claim_check_pools"));
}
