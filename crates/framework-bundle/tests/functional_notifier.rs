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

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::controller::{ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::Class;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::program::Program;
use symfony_notifier::dependency_injection::{NOTIFIER_INTERFACE, notifier_of};
use symfony_notifier::notification::{IMPORTANCE_URGENT, Notification};
use symfony_notifier::recipient::{Recipient, SharedRecipient};

use super::functional_controllers::{action, program, redirect, response, thrown};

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

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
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

    response("", 200)
}

/// `sendAndRedirectAction($notifier, $subject)`.
fn send_and_redirect_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let notifier = arguments
        .first()
        .and_then(notifier_of)
        .ok_or_else(|| thrown("The notifier argument is missing."))?;
    let subject = arguments
        .get(1)
        .and_then(Value::to_php_string)
        .map_or_default(|subject| subject.to_string_lossy().into_owned());
    notifier
        .send(&Notification::shared(&subject, &["chat/slack"]), &[])
        .map_err(thrown)?;
    redirect("/notification_sent")
}

/// `sentAction()`.
fn sent_action(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    response("", 200)
}

/// The program the controller is.
pub fn notification_controller_program() -> Program {
    let notifier = || Parameter::new("notifier").typed(NOTIFIER_INTERFACE);
    program([Class::new(NOTIFICATION_CONTROLLER)
        .with_method(action(
            NOTIFICATION_CONTROLLER,
            "indexAction",
            vec![notifier()],
            Vec::new(),
            index_action,
        ))
        .with_method(action(
            NOTIFICATION_CONTROLLER,
            "sendAndRedirectAction",
            vec![notifier(), Parameter::new("subject").typed("string")],
            Vec::new(),
            send_and_redirect_action,
        ))
        .with_method(action(
            NOTIFICATION_CONTROLLER,
            "sentAction",
            Vec::new(),
            Vec::new(),
            sent_action,
        ))])
}
