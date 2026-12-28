//! `FrameworkBundle`'s functional test bundle `RoutingConditionServiceBundle`:
//! the bundle (no extension), its services, which route conditions call
//! through `service()` (PHP objects with upstream's methods; their
//! `#[AsRoutingConditionService]` attributes are the recorded class
//! metadata), and `DefaultController`'s actions as the program a kernel's
//! controller resolver finds (`symfony_http_kernel::program`; the
//! `#[Route]` attributes are the recorded class metadata).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/RoutingConditionServiceBundle/RoutingConditionServiceBundle.php Tests/Functional/Bundle/RoutingConditionServiceBundle/Controller/DefaultController.php Tests/Functional/Bundle/RoutingConditionServiceBundle/Service/AutoConfiguredNonAliasedService.php Tests/Functional/Bundle/RoutingConditionServiceBundle/Service/AutoConfiguredService.php Tests/Functional/Bundle/RoutingConditionServiceBundle/Service/FooOriginalService.php Tests/Functional/Bundle/RoutingConditionServiceBundle/Service/FooReplacementService.php Tests/Functional/Bundle/RoutingConditionServiceBundle/Service/LegacyAutoConfiguredService.php Tests/Functional/Bundle/RoutingConditionServiceBundle/Service/ManuallyTaggedService.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::controller::{Controller, ControllerResult};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;

/// The bundle's namespace.
const NAMESPACE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\RoutingConditionServiceBundle\\";

/// Upstream's `RoutingConditionServiceBundle.php`, the file the bundle's
/// path comes from.
const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/framework-bundle/Tests/Functional/Bundle/RoutingConditionServiceBundle/RoutingConditionServiceBundle.php"
);

/// `RoutingConditionServiceBundle`.
pub struct RoutingConditionServiceBundle;

impl RoutingConditionServiceBundle {
    /// `new RoutingConditionServiceBundle()`.
    pub fn bundle() -> Bundle<Self> {
        Bundle::new(format!("{NAMESPACE}RoutingConditionServiceBundle"), Self)
    }
}

impl BundleSubclass for RoutingConditionServiceBundle {
    fn file_name(&self) -> String {
        FILE.to_owned()
    }
}

/// A method of a service: its name and what it returns.
type ServiceMethod = (&'static str, fn(&[Value]) -> Value);

/// A service class and its constructor.
type Service = (&'static str, fn() -> Value);

/// A service of `Service\`: `methods` return their values.
fn service(class: &'static str, methods: &[ServiceMethod]) -> Value {
    let class = format!("{NAMESPACE}Service\\{class}");
    let mut object = ServiceObject::new(&class).implements(&class);
    for &(name, method) in methods {
        object = object.method(name, move |_, arguments| Ok(method(arguments)));
    }
    object.into_value()
}

/// Declares the constructors of the bundle's services.
pub fn register_services(registry: &mut DiRegistry) {
    let services: [Service; 6] = [
        ("AutoConfiguredNonAliasedService", || {
            service(
                "AutoConfiguredNonAliasedService",
                &[
                    ("alwaysTrue", |_| Value::Bool(true)),
                    ("alwaysFalse", |_| Value::Bool(false)),
                ],
            )
        }),
        ("AutoConfiguredService", || {
            // `flip(bool $value): bool`: `!$value`.
            service(
                "AutoConfiguredService",
                &[("flip", |arguments| {
                    Value::Bool(!arguments.first().is_some_and(Value::is_truthy))
                })],
            )
        }),
        ("FooOriginalService", || {
            service(
                "FooOriginalService",
                &[("isAllowed", |_| Value::Bool(true))],
            )
        }),
        ("FooReplacementService", || {
            service(
                "FooReplacementService",
                &[("isAllowed", |_| Value::Bool(false))],
            )
        }),
        ("LegacyAutoConfiguredService", || {
            service(
                "LegacyAutoConfiguredService",
                &[("alwaysTrue", |_| Value::Bool(true))],
            )
        }),
        ("ManuallyTaggedService", || {
            service(
                "ManuallyTaggedService",
                &[
                    ("giveMeTrue", |_| Value::Bool(true)),
                    ("giveMeFalse", |_| Value::Bool(false)),
                ],
            )
        }),
    ];
    for (class, constructor) in services {
        registry.add_implementation(
            ClassMetadata::class(&format!("{NAMESPACE}Service\\{class}"))
                .with_constructor(move |_| Ok(constructor())),
        );
    }
}

/// `DefaultController::class`.
const DEFAULT_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\RoutingConditionServiceBundle\\Controller\\DefaultController";

/// An action of `DefaultController`: `return new Response();`.
fn action(method: &str) -> Method {
    let name = format!("{DEFAULT_CONTROLLER}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name);
    Method::new(method, unbound).with_this(|_, _| {
        let response = Response::new(
            None::<php2rs_compatibility_tools::value::PhpString>,
            200,
            ResponseHeaderBag::empty(),
        )
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    })
}

/// The program `DefaultController` is.
pub fn default_controller_program() -> Program {
    let mut classes = ClassRegistry::new();
    let mut class = Class::new(DEFAULT_CONTROLLER);
    for method in [
        "allowedByManuallyTagged",
        "allowedByAutoConfigured",
        "allowedByAutoConfiguredNonAliased",
        "allowedByLegacyAutoConfigured",
        "deniedByManuallyTagged",
        "deniedByAutoConfigured",
        "deniedByAutoConfiguredNonAliased",
        "deniedByOverriddenAlias",
    ] {
        class = class.with_method(action(method));
    }
    if let Err(error) = classes.declare_class(class) {
        panic!("DefaultController: {error:?}");
    }
    Program::new(classes, Registry::default())
}
