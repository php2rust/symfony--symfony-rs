//! Port of `Tests/Event/Sms/SmsEventTest.php`.
//!
//! Upstream: symfony/remote-event Tests/Event/Sms/SmsEventTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_remote_event::event::SmsEvent;

#[test]
fn test_phone() {
    let mut event = SmsEvent::new("name", "id", PhpArray::new());
    let phone = "0102030405";
    event.set_recipient_phone(phone);
    assert_eq!(phone, event.get_recipient_phone());
}
