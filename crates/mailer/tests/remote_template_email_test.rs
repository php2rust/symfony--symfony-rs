//! The test file's `RemoteTemplateEmailTestToStringGadget` is [`Gadget`],
//! declared to `unserialize()` as the test file declares it to PHP.
//!
//! Upstream: symfony/mailer Tests/RemoteTemplateEmailTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value, php_array};
use php2rs_rustfony_mailer::{RemoteTemplateEmail, RemoteTemplateEmailExt};
use symfony_mime::part::{Body, Part};
use symfony_mime::serialization::{
    serialize_message, serialize_message_data, serialize_payload, unserialize_message,
    unserialize_message_with,
};
use symfony_mime::{AnyMessage, Class, Email};

fn email() -> Email {
    let mut email = RemoteTemplateEmail::create(None, None);
    email.from(["fabien@symfony.com"]).expect("from");
    email.to(["you@example.com"]).expect("to");
    email
}

fn email_with_template() -> Email {
    let mut email = email();
    email
        .remote_template(Some("welcome"), PhpArray::new())
        .expect("template");
    email
}

fn assert_invalid(email: &Email, message: &str) {
    let error = email.ensure_validity().expect_err("not valid");
    assert_eq!(Class::Logic, error.class());
    assert_eq!(message, error.message());
}

const NO_BODY: &str = "An email using a remote template cannot have a text or an HTML part; its body is rendered by the mail provider.";

#[test]
fn testTemplate() {
    let mut email = RemoteTemplateEmail::create(None, None);
    assert_eq!(None, email.get_remote_template());

    let variables = php_array!["firstName" => "Fabien"];
    email
        .remote_template(Some("welcome"), variables.clone())
        .expect("template");
    let template = email.get_remote_template().expect("a template");
    assert_eq!("welcome", template.get_reference());
    assert_eq!(&variables, template.get_variables());

    email
        .remote_template(None, PhpArray::new())
        .expect("template");
    assert_eq!(None, email.get_remote_template());
}

#[test]
fn testEnsureValidityWithTemplateAndNoBody() {
    email_with_template().ensure_validity().expect("valid");
}

#[test]
fn testEnsureValidityWithTemplateAndTextBody() {
    let mut email = email_with_template();
    email
        .text(Some(Body::from("some text")), "utf-8")
        .expect("text");

    assert_invalid(&email, NO_BODY);
}

#[test]
fn testEnsureValidityWithTemplateAndHtmlBody() {
    let mut email = email_with_template();
    email
        .html(Some(Body::from("<b>some html</b>")), "utf-8")
        .expect("html");

    assert_invalid(&email, NO_BODY);
}

#[test]
fn testEnsureValidityWithoutTemplateStillRequiresABody() {
    assert_invalid(
        &email(),
        "A message must have a text or an HTML part or attachments.",
    );
}

#[test]
fn testGetBodyReturnsAPlaceholderWhenATemplateIsSet() {
    let Part::Text(body) = email_with_template().get_body().expect("body") else {
        panic!("a TextPart");
    };
    let body = String::from_utf8(body.get_body().expect("text")).expect("UTF-8");
    assert_eq!(
        "This email is rendered by the mail provider from its \"welcome\" template.",
        body
    );
}

#[test]
fn testSerialization() {
    let mut email = email();
    let variables = php_array!["firstName" => "Fabien"];
    email
        .remote_template(Some("welcome"), variables.clone())
        .expect("template");

    let serialized = serialize_message(&mut AnyMessage::from(email)).expect("serialized");
    let Some(AnyMessage::Email(email)) = unserialize_message(&serialized).expect("a message")
    else {
        panic!("an e-mail")
    };
    let template = email.get_remote_template().expect("a template");
    assert_eq!("welcome", template.get_reference());
    assert_eq!(&variables, template.get_variables());
    assert_eq!(b"fabien@symfony.com", email.get_from()[0].get_address());
}

/// Whether the gadget's `__toString()` ran.
static FIRED: AtomicBool = AtomicBool::new(false);

/// `RemoteTemplateEmailTestToStringGadget`.
#[derive(Debug)]
struct Gadget;

const GADGET: &str = "Symfony\\Component\\Mailer\\Tests\\RemoteTemplateEmailTestToStringGadget";

impl PhpObject for Gadget {
    fn class(&self) -> &'static str {
        GADGET
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        FIRED.store(true, Ordering::SeqCst);
        Some(PhpString::from(""))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

#[test]
fn testUnserializeRejectsInvalidTemplateSlot() {
    let mut data =
        serialize_message_data(&mut AnyMessage::from(email_with_template())).expect("data");
    data.insert(0i64, Value::new_object(Gadget));
    let payload = serialize_payload(RemoteTemplateEmail::CLASS, &data);

    let error = unserialize_message_with(&payload, |classes| {
        classes.allow_with(
            GADGET,
            Arc::new(|_| php2rs_compatibility_tools::value::value::new_object(Gadget)),
        );
    })
    .expect_err("Expected BadMethodCallException.");
    assert_eq!(Class::BadMethodCall, error.class());
    assert!(
        !FIRED.load(Ordering::SeqCst),
        "__toString gadget must not fire during unserialize"
    );
}

/// What PHP 8.4 gives for the template of `serialize()` of an e-mail with
/// `template('welcome', ['a' => 1])`: the private properties.
#[test]
fn serialized_template_has_the_private_properties() {
    let mut email = email();
    email
        .remote_template(Some("welcome"), php_array!["a" => 1i64])
        .expect("template");
    let serialized = serialize_message(&mut AnyMessage::from(email)).expect("serialized");
    let expected = "O:39:\"Symfony\\Component\\Mailer\\RemoteTemplate\":2:{s:50:\"\0Symfony\\Component\\Mailer\\RemoteTemplate\0reference\";s:7:\"welcome\";s:50:\"\0Symfony\\Component\\Mailer\\RemoteTemplate\0variables\";a:1:{s:1:\"a\";i:1;}}";
    assert!(
        String::from_utf8_lossy(&serialized).contains(expected),
        "{}",
        String::from_utf8_lossy(&serialized)
    );
}
