//! Port of Symfony\Bridge\Twig\Tests\Mime\TemplatedEmailTest.php.
//!
//! testSymfonySerialize needs symfony/serializer's `MimeMessageNormalizer`
//! for a `TemplatedEmail`: not ported yet. The test file's
//! `TemplatedEmailToStringGadget` is [`Gadget`], declared to
//! `unserialize()` as the test file declares it to PHP.
//!
//! Upstream: symfony/twig-bridge Tests/Mime/TemplatedEmailTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php_value::{PhpArray, PhpObject, PhpString, Value, php_array};
use symfony_mime::serialization::{
    serialize_message, serialize_message_data, serialize_payload, unserialize_message,
    unserialize_message_with,
};
use symfony_mime::{AnyMessage, Class};
use symfony_twig_bridge::mime::{TemplatedEmail, TemplatedEmailExt};

#[test]
fn test() {
    let mut email = TemplatedEmail::create(None, None);
    let context = php_array!["product" => Value::from("Symfony")];
    email.context(context.clone()).unwrap();
    assert_eq!(context, email.get_context().unwrap());

    let template = "text";
    email.text_template(Some(template)).unwrap();
    assert_eq!(
        Some(template.to_owned()),
        email.get_text_template().unwrap()
    );

    let template = "html";
    email.html_template(Some(template)).unwrap();
    assert_eq!(
        Some(template.to_owned()),
        email.get_html_template().unwrap()
    );
}

#[test]
fn testSerialize() {
    symfony_twig_bridge::mime::register();
    let mut email = TemplatedEmail::create(None, None);
    let context = php_array!["a" => Value::from("b")];
    let locale = "fr_FR";
    email
        .text_template(Some("text.txt.twig"))
        .unwrap()
        .html_template(Some("text.html.twig"))
        .unwrap()
        .context(context.clone())
        .unwrap()
        .locale(Some(locale))
        .unwrap();

    let serialized = serialize_message(&mut AnyMessage::from(email)).unwrap();
    let Some(AnyMessage::Email(email)) = unserialize_message(&serialized).unwrap() else {
        panic!("an e-mail")
    };
    assert_eq!(
        Some("text.txt.twig".to_owned()),
        email.get_text_template().unwrap()
    );
    assert_eq!(
        Some("text.html.twig".to_owned()),
        email.get_html_template().unwrap()
    );
    assert_eq!(context, email.get_context().unwrap());
    assert_eq!(Some(locale.to_owned()), email.get_locale().unwrap());
}

/// Whether a gadget's `__toString()` ran.
static FIRED: AtomicBool = AtomicBool::new(false);

/// `TemplatedEmailToStringGadget`: a `Stringable` whose `__toString()`
/// records that it ran.
#[derive(Debug)]
struct Gadget;

const GADGET: &str = "Symfony\\Bridge\\Twig\\Tests\\Mime\\TemplatedEmailToStringGadget";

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

#[rstest::rstest]
#[case::htmlTemplate(0)]
#[case::textTemplate(1)]
#[case::locale(4)]
fn testUnserializeRejectsObjectInTypedStringProperty(#[case] slot: i64) {
    let mut email = TemplatedEmail::create(None, None);
    email
        .html_template(Some("html.twig"))
        .unwrap()
        .text_template(Some("text.twig"))
        .unwrap()
        .locale(Some("en"))
        .unwrap();
    let mut data = serialize_message_data(&mut AnyMessage::from(email)).unwrap();
    data.insert(slot, Value::new_object(Gadget));
    let payload = serialize_payload(TemplatedEmail::CLASS, &data);
    FIRED.store(false, Ordering::SeqCst);

    symfony_twig_bridge::mime::register();
    let error = unserialize_message_with(&payload, |classes| {
        classes.allow_with(GADGET, Arc::new(|_| php_value::value::new_object(Gadget)));
    })
    .expect_err("Expected BadMethodCallException.");
    assert_eq!(Class::BadMethodCall, error.class());

    assert!(
        !FIRED.load(Ordering::SeqCst),
        "__toString gadget must not fire during unserialize"
    );
}
