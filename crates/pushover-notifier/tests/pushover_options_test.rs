//! Upstream: symfony/pushover-notifier Tests/PushoverOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_pushover_notifier::PushoverOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testSound() {
    assert_same_array(
        PhpArray::from_iter([("sound", Value::from("updown"))]),
        PushoverOptions::default()
            .sound("updown")
            .unwrap()
            .to_array(),
    );
}

#[test]
fn testInvalidSound() {
    let error = PushoverOptions::default().sound("invalid").unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(
        error
            .message()
            .contains("Pushover notification sound must be one of")
    );
}
