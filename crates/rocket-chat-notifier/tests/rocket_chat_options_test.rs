//! Upstream: symfony/rocket-chat-notifier Tests/RocketChatOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_rocket_chat_notifier::RocketChatOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

fn attachment() -> PhpArray {
    PhpArray::from_iter([
        ("title", Value::from("Test Title")),
        ("text", Value::from("Test Text")),
        ("color", Value::from("#FF0000")),
    ])
}

#[test]
fn testRocketChatOptions() {
    let options = RocketChatOptions::new(attachment(), PhpArray::new());

    assert_same_array(
        PhpArray::from_iter([(
            "attachments",
            Value::Array(PhpArray::list([Value::Array(attachment())])),
        )]),
        options.to_array(),
    );

    assert_eq!(None, options.recipient_id());
}

#[test]
fn testRocketChatOptionsWithChannel() {
    let options = RocketChatOptions::default().channel("#general");

    assert_same_array(PhpArray::new(), options.to_array());

    assert_eq!(Some("#general".to_owned()), options.recipient_id());
}

#[test]
fn testRocketChatOptionsWithPersonalMessage() {
    let options = RocketChatOptions::default().channel("@username");

    assert_eq!(Some("@username".to_owned()), options.recipient_id());
}

#[test]
fn testRocketChatOptionsWithComplexAttachments() {
    let field = |title: &str, value: &str, short: bool| {
        Value::Array(PhpArray::from_iter([
            ("title", Value::from(title)),
            ("value", Value::from(value)),
            ("short", Value::Bool(short)),
        ]))
    };
    let attachments = PhpArray::from_iter([
        ("title", Value::from("Rocket.Chat")),
        ("title_link", Value::from("https://rocket.chat")),
        (
            "text",
            Value::from("Rocket.Chat, the best open source chat"),
        ),
        (
            "image_url",
            Value::from("https://rocket.chat/images/mockup.png"),
        ),
        ("color", Value::from("#764FA5")),
        (
            "fields",
            Value::Array(PhpArray::list([
                field("Priority", "High", false),
                field("Type", "Post", true),
            ])),
        ),
    ]);

    let options = RocketChatOptions::new(attachments.clone(), PhpArray::new());

    assert_same_array(
        PhpArray::from_iter([(
            "attachments",
            Value::Array(PhpArray::list([Value::Array(attachments)])),
        )]),
        options.to_array(),
    );
}

/// `assertSame($options, $result)`: the builder returns the options it
/// was given (by value here), with the channel set.
#[test]
fn testRocketChatOptionsChaining() {
    let options = RocketChatOptions::default();

    let result = options.channel("#tech");

    assert_eq!(Some("#tech".to_owned()), result.recipient_id());
}

#[test]
fn testEmptyAttachments() {
    let options = RocketChatOptions::default();

    assert_same_array(PhpArray::new(), options.to_array());
}
