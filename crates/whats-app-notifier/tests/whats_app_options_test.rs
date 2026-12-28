//! Upstream: symfony/whats-app-notifier Tests/WhatsAppOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_whats_app_notifier::WhatsAppOptions;
use php2rs_rustfony_whats_app_notifier::whats_app_options::Template;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testGetRecipientIdReturnsTheConfiguredPhoneNumber() {
    let options = WhatsAppOptions::default().recipient_phone_number("5491112345678");

    assert_eq!(Some("5491112345678"), options.recipient_id().as_deref());
}

#[test]
fn testGetRecipientIdIsNullByDefault() {
    assert_eq!(None, WhatsAppOptions::default().recipient_id());
}

#[test]
fn testGetTemplateIsNullByDefault() {
    assert_eq!(None, WhatsAppOptions::default().get_template());
}

#[test]
fn testGetTemplateReturnsTheConfiguredTemplate() {
    let options = WhatsAppOptions::default().template("recordatorio_turno", "es_AR", &["Ana"]);

    assert_eq!(
        Some(&Template {
            name: "recordatorio_turno".to_owned(),
            language_code: "es_AR".to_owned(),
            body_parameters: vec!["Ana".to_owned()],
        }),
        options.get_template()
    );
}

#[test]
fn testToArrayWithoutATemplate() {
    let options = WhatsAppOptions::default().recipient_phone_number("5491112345678");

    assert_same_array(
        PhpArray::from_iter([
            ("recipientPhoneNumber", Value::from("5491112345678")),
            ("template", Value::Null),
        ]),
        options.to_array(),
    );
}

#[test]
fn testToArrayWithATemplate() {
    let options = WhatsAppOptions::default()
        .recipient_phone_number("5491112345678")
        .template("recordatorio_turno", "es_AR", &["Ana", "Corte de pelo"]);

    assert_same_array(
        PhpArray::from_iter([
            ("recipientPhoneNumber", Value::from("5491112345678")),
            (
                "template",
                Value::Array(PhpArray::from_iter([
                    ("name", Value::from("recordatorio_turno")),
                    ("languageCode", Value::from("es_AR")),
                    (
                        "bodyParameters",
                        Value::Array(PhpArray::list([
                            Value::from("Ana"),
                            Value::from("Corte de pelo"),
                        ])),
                    ),
                ])),
            ),
        ]),
        options.to_array(),
    );
}
