//! Upstream: symfony/mobyt-notifier Tests/MobytOptionsTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_mobyt_notifier::MobytOptions;
use rstest::rstest;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::{
    IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_MEDIUM, IMPORTANCE_URGENT, Notification,
};
use symfony_notifier::test::assert_same_array;

const UNSUPPORTED: &str = "The message type \"foo-bar\" is not supported; supported message types are: \"N\", \"L\", \"LL\"";

#[rstest]
#[case::d0(IMPORTANCE_URGENT, MobytOptions::MESSAGE_TYPE_QUALITY_HIGH)]
#[case::d1(IMPORTANCE_HIGH, MobytOptions::MESSAGE_TYPE_QUALITY_HIGH)]
#[case::d2(IMPORTANCE_MEDIUM, MobytOptions::MESSAGE_TYPE_QUALITY_MEDIUM)]
#[case::d3(IMPORTANCE_LOW, MobytOptions::MESSAGE_TYPE_QUALITY_LOW)]
fn testFromNotification(#[case] importance: &str, #[case] expected_message_type: &str) {
    let notification = Notification::new("Foo", &[]);
    notification.importance(importance);

    let options = MobytOptions::from_notification(&notification).to_array();

    assert_eq!(
        Some(&Value::from(expected_message_type)),
        options.get(&Key::from("message_type"))
    );
}

#[test]
fn testFromNotificationDefaultLevel() {
    let notification = Notification::new("Foo", &[]);
    notification.importance("Bar");

    let options = MobytOptions::from_notification(&notification).to_array();

    assert_eq!(
        Some(&Value::from(MobytOptions::MESSAGE_TYPE_QUALITY_HIGH)),
        options.get(&Key::from("message_type"))
    );
}

#[rstest]
#[case::d0(MobytOptions::MESSAGE_TYPE_QUALITY_HIGH)]
#[case::d1(MobytOptions::MESSAGE_TYPE_QUALITY_MEDIUM)]
#[case::d2(MobytOptions::MESSAGE_TYPE_QUALITY_LOW)]
fn testMessageType(#[case] message_type: &str) {
    let mobyt_options = MobytOptions::default().message_type(message_type).unwrap();

    assert_same_array(
        PhpArray::from_iter([("message_type", Value::from(message_type))]),
        mobyt_options.to_array(),
    );
}

#[test]
fn testCallingMessageTypeMethodWithUnknownTypeThrowsInvalidArgumentException() {
    let mobyt_options = MobytOptions::default();

    let error = mobyt_options.message_type("foo-bar").unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(error.message().contains(UNSUPPORTED));
}

#[test]
fn testSettingMessageTypeViaConstructorWithUnknownTypeThrowsInvalidArgumentException() {
    let error = MobytOptions::new(PhpArray::from_iter([(
        "message_type",
        Value::from("foo-bar"),
    )]))
    .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(error.message().contains(UNSUPPORTED));
}
