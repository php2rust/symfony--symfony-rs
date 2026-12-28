//! Port of Symfony\Bundle\FrameworkBundle\Controller\ControllerResolver.php:
//! `ContainerControllerResolver` whose `instantiateController()` makes
//! sure an `AbstractController` has its container: `setContainer()` with
//! the resolver's container must return the one the controller already
//! has (then set back), else a `LogicException` is thrown.
//!
//! The controller is any object whose class is an `AbstractController`
//! (`instanceof`); its `setContainer()` is called by name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Controller/ControllerResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_kernel::controller_resolver::InstantiateHook;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};

use super::services;

/// `ControllerResolver::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerResolver";

/// `AbstractController::class`.
const ABSTRACT_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController";

/// `instantiateController($class)` after the parent's: the override, for
/// the resolver's `$container`.
pub fn instantiate_hook(container: &Value) -> InstantiateHook {
    let container = container.clone();
    Arc::new(move |class: &[u8], controller: Value| {
        let Some(object) = controller
            .as_object()
            .filter(|o| o.instance_of(ABSTRACT_CONTROLLER))
        else {
            return Ok(controller);
        };

        let set_container = |value: Value| -> Result<Value, Throwable> {
            object
                .call_method("setContainer", &[value])
                .unwrap_or(Ok(Value::Null))
                .map_err(|e| Arc::new(e) as Throwable)
        };

        let previous_container = set_container(container.clone())?;
        if previous_container.is_null() {
            return Err(Arc::new(PhpException::new(
                PhpClass::LogicException,
                format!(
                    "\"{}\" has no container set, did you forget to define it as a service subscriber?",
                    String::from_utf8_lossy(class)
                ),
            )));
        }

        set_container(previous_container)?;

        Ok(controller.clone())
    })
}

/// `new ControllerResolver($container, $logger)`, a constructor of a
/// container's class registry, over the thread's declared program and
/// the controllers of the bundle.
///
/// # Errors
///
/// The first argument is not a container.
pub fn constructor(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    symfony_http_kernel::services::controller_resolver_with(
        CLASS,
        arguments,
        services::program_classes(),
        Some(&instantiate_hook),
    )
}

/// Declares the constructor to `registry`.
pub fn register_class(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(CLASS)
        .map_or_else(
            || symfony_dependency_injection::class_metadata::ClassMetadata::class(CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(constructor);
    registry.add_class(metadata);
}
