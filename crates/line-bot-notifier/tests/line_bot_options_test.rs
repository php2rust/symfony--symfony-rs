//! Upstream: symfony/line-bot-notifier Tests/LineBotOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_line_bot_notifier::LineBotOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

fn to_test_receiver() -> PhpArray {
    PhpArray::from_iter([("to", Value::from("testReceiver"))])
}

#[test]
fn testEmptyOptions() {
    let options = LineBotOptions::default();

    assert_same_array(PhpArray::new(), options.to_array());
    assert_eq!(None, options.recipient_id());
}

#[test]
fn testTo() {
    let options = LineBotOptions::default().to("testReceiver");

    assert_same_array(to_test_receiver(), options.to_array());
    assert_eq!(Some("testReceiver".to_owned()), options.recipient_id());
}

#[test]
fn testConstructWithOptions() {
    let options = LineBotOptions::new(to_test_receiver());

    assert_same_array(to_test_receiver(), options.to_array());
    assert_eq!(Some("testReceiver".to_owned()), options.recipient_id());
}
