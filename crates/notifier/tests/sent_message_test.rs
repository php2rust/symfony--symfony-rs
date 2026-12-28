//! Upstream: symfony/notifier Tests/Message/SentMessageTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_notifier::message::{SentMessage, same};

use crate::support::DummyMessage;

#[test]
fn test() {
    let original_message = DummyMessage::shared();

    let sent_message = SentMessage::new(
        original_message.clone(),
        "any",
        PhpArray::from_iter([("foo", Value::from("bar"))]),
    );
    sent_message.set_message_id("the_id");

    assert!(same(&original_message, sent_message.get_original_message()));
    assert_eq!("any", sent_message.get_transport());
    assert_eq!(Some("the_id".to_owned()), sent_message.get_message_id());
    assert!(
        Value::from(PhpArray::from_iter([("foo", Value::from("bar"))]))
            .identical(&Value::from(sent_message.get_info().clone()))
    );
    assert!(Value::from("bar").identical(&sent_message.get_info_key("foo")));
    assert!(Value::Null.identical(&sent_message.get_info_key("not_existing")));
}
