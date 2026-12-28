//! Upstream: symfony/google-chat-notifier Tests/GoogleChatOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_google_chat_notifier::GoogleChatOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

fn object<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Array(PhpArray::from_iter(entries))
}

#[test]
fn testToArrayWithCardV2() {
    let options = GoogleChatOptions::default();

    let card_v2 = PhpArray::from_iter([
        (
            "header",
            object([
                ("title", Value::from("Sasha")),
                ("subtitle", Value::from("Software Engineer")),
                (
                    "imageUrl",
                    Value::from(
                        "https://developers.google.com/chat/images/quickstart-app-avatar.png",
                    ),
                ),
                ("imageType", Value::from("CIRCLE")),
                ("imageAltText", Value::from("Avatar for Sasha")),
            ]),
        ),
        (
            "sections",
            Value::Array(PhpArray::list([object([
                ("header", Value::from("Contact Info")),
                ("collapsible", Value::from(true)),
                (
                    "widgets",
                    object([(
                        "decoratedText",
                        object([
                            ("startIcon", object([("knownIcon", Value::from("EMAIL"))])),
                            ("text", Value::from("sasha@example.com")),
                        ]),
                    )]),
                ),
            ])])),
        ),
    ]);

    let options = options.text("Hello Bot").card_v2(card_v2.clone());

    let expected = PhpArray::from_iter([
        ("text", Value::from("Hello Bot")),
        (
            "cardsV2",
            Value::Array(PhpArray::list([Value::Array(card_v2)])),
        ),
    ]);

    assert_same_array(expected, options.to_array());
}

#[test]
fn testOptionsWithThread() {
    let thread = "fgh.ijk";
    let options = GoogleChatOptions::default().set_thread_key(Some(thread));
    assert_eq!(Some(thread), options.get_thread_key());
    let options = options.set_thread_key(None);
    assert_eq!(None, options.get_thread_key());
}
