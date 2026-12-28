//! `FrameworkBundle`'s functional `TestBundle` controller
//! `EmailController`: its container constructor and the program its
//! `indexAction()` is. The action sends two emails, each with the
//! controller's own source file as a `DataPart` attachment (read from
//! `upstream/`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/Controller/EmailController.php

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_kernel::controller::{ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::Class;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::program::Program;
use symfony_mailer::SharedMessage;
use symfony_mailer::dependency_injection::{MAILER_INTERFACE, mailer_of};
use symfony_mime::address::{Address, AddressArg};
use symfony_mime::email::Email;
use symfony_mime::part::{Body, DataPart};

use super::functional_controllers::{action, program, redirect, response, thrown};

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
    response("", 200)
}

/// `sendAndRedirectAction($mailer, $subject)`.
fn send_and_redirect_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let mailer = arguments
        .first()
        .and_then(mailer_of)
        .ok_or_else(|| thrown("The mailer argument is missing."))?;
    let subject = arguments
        .get(1)
        .and_then(Value::to_php_string)
        .map_or_default(|subject| subject.to_string_lossy().into_owned());
    let mut email = Email::new(None, None);
    email.to(["fabien@symfony.com"]).map_err(thrown)?;
    email.from(["fabien@symfony.com"]).map_err(thrown)?;
    email.subject(subject.as_str()).map_err(thrown)?;
    email
        .text(Some(Body::from("Bar!")), "utf-8")
        .map_err(thrown)?;
    mailer
        .send(&SharedMessage::from(email), None)
        .map_err(thrown)?;
    redirect("/email_sent")
}

/// `sentAction()`.
fn sent_action(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    response("", 200)
}

/// The program the controller is.
pub fn email_controller_program() -> Program {
    let mailer = || Parameter::new("mailer").typed(MAILER_INTERFACE);
    program([Class::new(EMAIL_CONTROLLER)
        .with_method(action(
            EMAIL_CONTROLLER,
            "indexAction",
            vec![mailer()],
            Vec::new(),
            index_action,
        ))
        .with_method(action(
            EMAIL_CONTROLLER,
            "sendAndRedirectAction",
            vec![mailer(), Parameter::new("subject").typed("string")],
            Vec::new(),
            send_and_redirect_action,
        ))
        .with_method(action(
            EMAIL_CONTROLLER,
            "sentAction",
            Vec::new(),
            Vec::new(),
            sent_action,
        ))])
}
