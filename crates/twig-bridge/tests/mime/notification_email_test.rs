//! Port of Symfony\Bridge\Twig\Tests\Mime\NotificationEmailTest.php.
//!
//! `assertEquals()` of two arrays does not compare the order of their
//! keys: those comparisons sort the keys first ([`sorted`]);
//! `assertSame()` compares the order.
//!
//! Upstream: symfony/twig-bridge Tests/Mime/NotificationEmailTest.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use rstest::rstest;
use symfony_mime::AnyMessage;
use symfony_mime::email::PRIORITY_HIGHEST;
use symfony_mime::header::HeaderBody;
use symfony_mime::serialization::{serialize_message, unserialize_message};
use symfony_twig_bridge::mime::notification_email::{
    IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_MEDIUM, IMPORTANCE_URGENT,
};
use symfony_twig_bridge::mime::{NotificationEmail, NotificationEmailExt, TemplatedEmailExt};

/// The array with its keys sorted: `assertEquals()` of arrays.
fn sorted(array: &PhpArray) -> PhpArray {
    let mut array = array.clone();
    array.ksort();
    array
}

/// `new \Exception()`.
fn exception() -> Thrown {
    Thrown::new("Exception", "", 0)
}

#[test]
fn test() {
    let mut email = NotificationEmail::create(None, None);
    email
        .markdown("Foo")
        .unwrap()
        .exception(&exception())
        .unwrap()
        .importance(IMPORTANCE_HIGH)
        .unwrap()
        .action("Bar", "http://example.com/")
        .unwrap()
        .context(php_array!["a" => Value::from("b")])
        .unwrap();

    assert_eq!(
        sorted(&php_array![
            "importance" => Value::from(IMPORTANCE_HIGH),
            "content" => Value::from("Foo"),
            "exception" => Value::Bool(true),
            "action_text" => Value::from("Bar"),
            "action_url" => Value::from("http://example.com/"),
            "markdown" => Value::Bool(true),
            "raw" => Value::Bool(false),
            "a" => Value::from("b"),
            "footer_text" => Value::from("Notification email sent by Symfony"),
        ]),
        sorted(&email.get_context().unwrap())
    );
}

#[test]
fn testSerialize() {
    symfony_twig_bridge::mime::register();
    let mut email = NotificationEmail::create(None, None);
    email
        .content("Foo", true)
        .unwrap()
        .exception(&exception())
        .unwrap()
        .importance(IMPORTANCE_HIGH)
        .unwrap()
        .action("Bar", "http://example.com/")
        .unwrap()
        .context(php_array!["a" => Value::from("b")])
        .unwrap()
        .theme("example")
        .unwrap();
    let serialized = serialize_message(&mut AnyMessage::from(email)).unwrap();
    let Some(AnyMessage::Email(email)) = unserialize_message(&serialized).unwrap() else {
        panic!("an e-mail")
    };
    assert_eq!(NotificationEmail::CLASS, email.class());
    assert_eq!(
        sorted(&php_array![
            "importance" => Value::from(IMPORTANCE_HIGH),
            "content" => Value::from("Foo"),
            "exception" => Value::Bool(true),
            "action_text" => Value::from("Bar"),
            "action_url" => Value::from("http://example.com/"),
            "markdown" => Value::Bool(false),
            "raw" => Value::Bool(true),
            "a" => Value::from("b"),
            "footer_text" => Value::from("Notification email sent by Symfony"),
        ]),
        sorted(&email.get_context().unwrap())
    );

    assert_eq!(
        Some("@email/example/notification/body.html.twig".to_owned()),
        email.get_html_template().unwrap()
    );
}

#[test]
fn testTheme() {
    let mut email = NotificationEmail::create(None, None);
    email.theme("mine").unwrap();
    assert_eq!(
        Some("@email/mine/notification/body.html.twig".to_owned()),
        email.get_html_template().unwrap()
    );
    assert_eq!(
        Some("@email/mine/notification/body.txt.twig".to_owned()),
        email.get_text_template().unwrap()
    );
}

/// `$email->getPreparedHeaders()->get('Subject')->getValue()`.
fn prepared_subject(email: &symfony_mime::Email) -> String {
    let headers = email.get_prepared_headers().unwrap();
    let Some(HeaderBody::Text(subject)) = headers.get_header_body("Subject") else {
        panic!("a Subject header")
    };
    String::from_utf8(subject).unwrap()
}

#[test]
fn testSubject() {
    let mut email = NotificationEmail::create(None, None);
    email
        .from(["me@example.com"])
        .unwrap()
        .subject("Foo")
        .unwrap();
    assert_eq!("[LOW] Foo", prepared_subject(&email));
}

/// The context of the public e-mails of testPublicMail.
fn public_context() -> PhpArray {
    sorted(&php_array![
        "importance" => Value::Null,
        "content" => Value::from("Foo"),
        "exception" => Value::Bool(false),
        "action_text" => Value::from("Bar"),
        "action_url" => Value::from("http://example.com/"),
        "markdown" => Value::Bool(true),
        "raw" => Value::Bool(false),
        "a" => Value::from("b"),
        "footer_text" => Value::Null,
    ])
}

#[test]
fn testPublicMail() {
    let mut email = NotificationEmail::as_public_email(None, None);
    email
        .markdown("Foo")
        .unwrap()
        .action("Bar", "http://example.com/")
        .unwrap()
        .context(php_array!["a" => Value::from("b")])
        .unwrap();

    assert_eq!(public_context(), sorted(&email.get_context().unwrap()));

    let mut email = NotificationEmail::create(None, None);
    email
        .mark_as_public()
        .unwrap()
        .markdown("Foo")
        .unwrap()
        .action("Bar", "http://example.com/")
        .unwrap()
        .context(php_array!["a" => Value::from("b")])
        .unwrap();

    assert_eq!(public_context(), sorted(&email.get_context().unwrap()));
}

#[test]
fn testPublicMailSubject() {
    let mut email = NotificationEmail::as_public_email(None, None);
    email
        .from(["me@example.com"])
        .unwrap()
        .subject("Foo")
        .unwrap();
    assert_eq!("Foo", prepared_subject(&email));

    let mut email = NotificationEmail::create(None, None);
    email
        .mark_as_public()
        .unwrap()
        .from(["me@example.com"])
        .unwrap()
        .subject("Foo")
        .unwrap();
    assert_eq!("Foo", prepared_subject(&email));
}

#[test]
fn testContext() {
    let mut email = NotificationEmail::create(None, None);
    email
        .context(php_array!["some" => Value::from("context")])
        .unwrap();

    let defaults = || {
        php_array![
            "importance" => Value::from(IMPORTANCE_LOW),
            "content" => Value::from(""),
            "exception" => Value::Bool(false),
            "action_text" => Value::Null,
            "action_url" => Value::Null,
            "markdown" => Value::Bool(false),
            "raw" => Value::Bool(false),
            "footer_text" => Value::from("Notification email sent by Symfony"),
            "some" => Value::from("context"),
        ]
    };
    assert_eq!(defaults(), email.get_context().unwrap());

    let mut context = email.get_context().unwrap();
    context.insert("foo", Value::from("bar"));
    email.context(context).unwrap();

    let mut expected = defaults();
    expected.insert("foo", Value::from("bar"));
    assert_eq!(expected, email.get_context().unwrap());

    email.action("Action Text", "Action URL").unwrap();

    expected.insert("action_text", Value::from("Action Text"));
    expected.insert("action_url", Value::from("Action URL"));
    assert_eq!(expected, email.get_context().unwrap());
}

/// `$email->getPreparedHeaders()->get('X-Priority')?->getValue()`.
fn prepared_priority(email: &symfony_mime::Email) -> Option<String> {
    let headers = email.get_prepared_headers().unwrap();
    match headers.get_header_body("X-Priority")? {
        HeaderBody::Text(priority) => Some(String::from_utf8(priority).unwrap()),
        other => panic!("a text: {other:?}"),
    }
}

#[rstest]
#[case(IMPORTANCE_URGENT, "1 (Highest)")]
#[case(IMPORTANCE_HIGH, "2 (High)")]
#[case(IMPORTANCE_MEDIUM, "3 (Normal)")]
#[case(IMPORTANCE_LOW, "4 (Low)")]
fn testImportanceSetsThePriorityHeader(#[case] importance: &str, #[case] expected_priority: &str) {
    let mut email = NotificationEmail::create(None, None);
    email
        .from(["me@example.com"])
        .unwrap()
        .importance(importance)
        .unwrap();

    assert_eq!(
        Some(expected_priority),
        prepared_priority(&email).as_deref()
    );
}

#[test]
fn testExplicitPriorityWinsOverImportance() {
    let mut email = NotificationEmail::create(None, None);
    email
        .from(["me@example.com"])
        .unwrap()
        .importance(IMPORTANCE_LOW)
        .unwrap()
        .priority(PRIORITY_HIGHEST)
        .unwrap();

    assert_eq!(Some("1 (Highest)"), prepared_priority(&email).as_deref());
    assert_eq!(Some("1 (Highest)"), prepared_priority(&email).as_deref());
}

#[test]
fn testPublicMailHasNoPriorityHeader() {
    let mut email = NotificationEmail::as_public_email(None, None);
    email.from(["me@example.com"]).unwrap();

    assert_eq!(None, prepared_priority(&email));
    assert_eq!(None, prepared_priority(&email));
}
