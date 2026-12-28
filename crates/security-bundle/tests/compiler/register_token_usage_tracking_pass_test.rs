//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\RegisterTokenUsageTrackingPassTest.php.
//!
//! `UsageTrackingTokenStorage` is in the class registry with its
//! `enableUsageTracking()` method; `TokenStorage` without it.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/RegisterTokenUsageTrackingPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_security_bundle::dependency_injection::compiler::RegisterTokenUsageTrackingPass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};

const TOKEN_STORAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage";
const USAGE_TRACKING_TOKEN_STORAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\UsageTrackingTokenStorage";
const CONTEXT_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\ContextListener";

fn container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(TOKEN_STORAGE).with_method(MethodMetadata::public("setToken")),
    );
    registry.add_class(
        ClassMetadata::class(USAGE_TRACKING_TOKEN_STORAGE)
            .with_method(MethodMetadata::public("enableUsageTracking")),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

/// `->register('security.context_listener', ContextListener::class)->setArguments([...])`.
fn register_context_listener(container: &mut ContainerBuilder) {
    container
        .register("security.context_listener", Some(CONTEXT_LISTENER))
        .unwrap()
        .set_arguments(PhpArray::list([
            Value::from(Reference::new("security.untracked_token_storage")),
            Value::Array(PhpArray::new()),
            Value::from("main"),
            Value::from(Reference::with_behavior("logger", InvalidBehavior::Null)),
            Value::from(Reference::with_behavior(
                "event_dispatcher",
                InvalidBehavior::Null,
            )),
            Value::from(Reference::new("security.authentication.trust_resolver")),
        ]));
}

#[test]
fn testTokenStorageIsUntrackedIfSessionIsMissing() {
    let mut container = container();
    container
        .register("security.untracked_token_storage", Some(TOKEN_STORAGE))
        .unwrap();

    RegisterTokenUsageTrackingPass::new()
        .process(&mut container)
        .unwrap();

    assert!(container.has_alias("security.token_storage"));
    let alias = container.get_alias("security.token_storage").unwrap();
    assert_eq!("security.untracked_token_storage", alias.id());
    assert!(alias.is_public());
}

#[test]
fn testContextListenerIsNotModifiedIfTokenStorageDoesNotSupportUsageTracking() {
    let mut container = container();
    container
        .set_parameter("security.token_storage.class", TOKEN_STORAGE)
        .unwrap();
    register_context_listener(&mut container);
    container
        .register(
            "security.token_storage",
            Some("%security.token_storage.class%"),
        )
        .unwrap();
    container
        .register("security.untracked_token_storage", Some(TOKEN_STORAGE))
        .unwrap();

    RegisterTokenUsageTrackingPass::new()
        .process(&mut container)
        .unwrap();

    assert_eq!(
        6,
        container
            .get_definition("security.context_listener")
            .unwrap()
            .arguments()
            .len()
    );
}

#[test]
fn testContextListenerEnablesUsageTrackingIfSupportedByTokenStorage() {
    let mut container = container();
    container
        .set_parameter("security.token_storage.class", USAGE_TRACKING_TOKEN_STORAGE)
        .unwrap();
    container
        .register(
            "session.factory",
            Some("Symfony\\Component\\HttpFoundation\\Session\\SessionFactory"),
        )
        .unwrap();
    register_context_listener(&mut container);
    container
        .register(
            "security.token_storage",
            Some("%security.token_storage.class%"),
        )
        .unwrap();
    container
        .register("security.untracked_token_storage", Some(TOKEN_STORAGE))
        .unwrap();

    RegisterTokenUsageTrackingPass::new()
        .process(&mut container)
        .unwrap();

    let context_listener = container
        .get_definition("security.context_listener")
        .unwrap();
    assert_eq!(7, context_listener.arguments().len());
    let argument = context_listener.argument(6).unwrap();
    let argument = argument.as_array().unwrap();
    assert_eq!(
        Some(&Reference::new("security.token_storage")),
        argument.get(&Key::Int(0)).and_then(Reference::from_value)
    );
    assert_eq!(
        Some(&Value::from("enableUsageTracking")),
        argument.get(&Key::Int(1))
    );
    assert_eq!(2, argument.len());
}
