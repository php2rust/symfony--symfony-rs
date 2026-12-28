//! Port of Tests/Trigger/CallbackTriggerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/CallbackTriggerTest.php

use php2rs_rustfony_scheduler::trigger::{CallbackTrigger, TriggerInterface};

#[test]
fn testToString() {
    let trigger = CallbackTrigger::new(|_| Ok(None), None);
    let text = trigger.to_php_string();
    assert!(
        !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()),
        "{text}"
    );

    let trigger = CallbackTrigger::new(|_| Ok(None), Some(""));
    assert_eq!(trigger.to_php_string(), "");

    let trigger = CallbackTrigger::new(|_| Ok(None), Some("foo"));
    assert_eq!(trigger.to_php_string(), "foo");
}
