//! The functional test case `Notifier`: `TestBundle`'s controller
//! `NotificationController` (its container constructor and the program
//! its `indexAction()` is) and a stand-in for `MercureBundle`.
//!
//! `symfony/mercure-bundle` (symfony/symfony's require-dev) has no port:
//! the test case's `bundles.php` only needs its bundle, and its extension
//! only needs to take the `mercure` configuration of `config.yml`, as the
//! recorder's stand-in does (`symfony/mercure-notifier` is not installed,
//! so no notifier service uses the bundle).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/Controller/NotificationController.php

use std::sync::Arc;

use php_value::constants::Registry;
use php_value::{Handle, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_notifier::dependency_injection::{NOTIFIER_INTERFACE, notifier_of};
use symfony_notifier::notification::{IMPORTANCE_URGENT, Notification};
use symfony_notifier::recipient::{Recipient, SharedRecipient};

/// `NotificationController::class`.
pub const NOTIFICATION_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\NotificationController";

/// `MercureBundle::class`.
const MERCURE_BUNDLE: &str = "Symfony\\Bundle\\MercureBundle\\MercureBundle";

/// The stand-in's `MercureExtension`: takes any configuration.
struct MercureExtension;

impl ExtensionInterface for MercureExtension {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\MercureBundle\\DependencyInjection\\MercureExtension"
    }

    fn load(&self, _configs: &[PhpArray], _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "mercure".to_owned()
    }
}

/// The stand-in `MercureBundle`.
#[derive(Debug, Clone, Copy)]
pub struct MercureBundle;

impl MercureBundle {
    /// `new MercureBundle()`.
    pub fn bundle() -> Bundle<Self> {
        Bundle::new(MERCURE_BUNDLE.to_owned(), Self)
    }
}

impl BundleSubclass for MercureBundle {
    /// The bundle has no file: a path in the vendor directory it would
    /// be installed in, which does not exist.
    fn file_name(&self) -> String {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../upstream/symfony/mercure-bundle/src/MercureBundle.php"
        )
        .to_owned()
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(MercureExtension)))
    }
}

/// Declares the controller's container constructor.
pub fn register_services(registry: &mut DiRegistry) {
    registry.add_implementation(
        ClassMetadata::class(NOTIFICATION_CONTROLLER)
            .with_constructor(|_| Ok(ServiceObject::new(NOTIFICATION_CONTROLLER).into_value())),
    );
}

/// A PHP exception of a failed step.
fn thrown(error: impl std::fmt::Display) -> Throwable {
    PhpException::new(PhpClass::Error, error.to_string()).throwable()
}

/// `NotificationController::indexAction($notifier)`.
fn index_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let notifier = arguments
        .first()
        .and_then(notifier_of)
        .ok_or_else(|| thrown("The notifier argument is missing."))?;

    let first_notification = Notification::shared("Hello World!", &["chat/slack"]);
    first_notification.content("Symfony is awesome!");
    notifier.send(&first_notification, &[]).map_err(thrown)?;

    let second_notification = Notification::shared("New urgent notification", &[]);
    second_notification.importance(IMPORTANCE_URGENT);
    notifier.send(&second_notification, &[]).map_err(thrown)?;

    let third_notification = Notification::shared("Hello World!", &["sms"]);
    third_notification.content("Symfony is awesome!");
    let recipient: SharedRecipient = Arc::new(Recipient::new("", "112").map_err(thrown)?);
    notifier
        .send(&third_notification, &[recipient])
        .map_err(thrown)?;

    let response = Response::new(None::<&str>, 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The program the controller is.
pub fn notification_controller_program() -> Program {
    let name = format!("{NOTIFICATION_CONTROLLER}::indexAction");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters([Parameter::new("notifier").typed(NOTIFIER_INTERFACE)]);
    let mut classes = ClassRegistry::new();
    if let Err(error) = classes.declare_class(
        Class::new(NOTIFICATION_CONTROLLER)
            .with_method(Method::new("indexAction", unbound).with_this(index_action)),
    ) {
        panic!("NotificationController: {error:?}");
    }
    Program::new(classes, Registry::default())
}
