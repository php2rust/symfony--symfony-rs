//! `FrameworkBundle`'s functional `TestBundle` controller
//! `EmailController`: its container constructor and the program its
//! `indexAction()` is. The action sends two emails, each with the
//! controller's own source file as a `DataPart` attachment (read from
//! `upstream/`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/Controller/EmailController.php

use std::sync::Arc;

use php_value::constants::Registry;
use php_value::{Handle, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_mailer::SharedMessage;
use symfony_mailer::dependency_injection::{MAILER_INTERFACE, mailer_of};
use symfony_mime::address::{Address, AddressArg};
use symfony_mime::email::Email;
use symfony_mime::part::{Body, DataPart};

/// `EmailController::class`.
pub const EMAIL_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\EmailController";

/// The controller's source file (`__FILE__`).
const SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/framework-bundle/Tests/Functional/Bundle/TestBundle/Controller/EmailController.php"
);

/// Declares the controller's container constructor.
pub fn register_services(registry: &mut DiRegistry) {
    registry.add_implementation(
        ClassMetadata::class(EMAIL_CONTROLLER)
            .with_constructor(|_| Ok(ServiceObject::new(EMAIL_CONTROLLER).into_value())),
    );
}

/// A PHP exception of a failed step.
fn thrown(error: impl std::fmt::Display) -> Throwable {
    PhpException::new(PhpClass::Error, error.to_string()).throwable()
}

/// One of the two emails: to `to`, with the reply-to address `reply_to`.
fn email(to: &[&str], reply_to: AddressArg) -> Result<Email, Throwable> {
    let source = std::fs::read(SOURCE).map_err(thrown)?;
    let mut email = Email::new(None, None);
    email.to(to.iter().copied()).map_err(thrown)?;
    email.from(["fabien@symfony.com"]).map_err(thrown)?;
    email.subject("Foo").map_err(thrown)?;
    email.add_reply_to([reply_to]).map_err(thrown)?;
    email.add_cc(["cc@symfony.com"]).map_err(thrown)?;
    email
        .text(Some(Body::from("Bar!")), "utf-8")
        .map_err(thrown)?;
    email
        .html(Some(Body::from("<p>Foo</p>")), "utf-8")
        .map_err(thrown)?;
    email.add_part(
        DataPart::new(
            Body::from(source),
            Some(b"foobar.php".as_slice()),
            None,
            None,
        )
        .map_err(thrown)?,
    );
    Ok(email)
}

/// `EmailController::indexAction($mailer)`.
fn index_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let mailer = arguments
        .first()
        .and_then(mailer_of)
        .ok_or_else(|| thrown("The mailer argument is missing."))?;
    let first = email(&["fabien@symfony.com"], AddressArg::from("me@symfony.com"))?;
    mailer
        .send(&SharedMessage::from(first), None)
        .map_err(thrown)?;
    let second = email(
        &["fabien@symfony.com", "thomas@symfony.com"],
        AddressArg::from(Address::new("me@symfony.com", "Fabien Potencier").map_err(thrown)?),
    )?;
    mailer
        .send(&SharedMessage::from(second), None)
        .map_err(thrown)?;
    let response = Response::new(None::<&str>, 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The program the controller is.
pub fn email_controller_program() -> Program {
    let name = format!("{EMAIL_CONTROLLER}::indexAction");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters([Parameter::new("mailer").typed(MAILER_INTERFACE)]);
    let mut classes = ClassRegistry::new();
    if let Err(error) = classes.declare_class(
        Class::new(EMAIL_CONTROLLER)
            .with_method(Method::new("indexAction", unbound).with_this(index_action)),
    ) {
        panic!("EmailController: {error:?}");
    }
    Program::new(classes, Registry::default())
}
