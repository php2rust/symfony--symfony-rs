//! Port of Tests/Trigger/CallbackMessageProviderTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/CallbackMessageProviderTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_scheduler::generator::MessageContext;
use php2rs_rustfony_scheduler::trigger::{
    CallbackMessageProvider, MessageProviderInterface, Messages,
};

use crate::support::{StubTrigger, std_class};

#[test]
fn testToString() {
    let context = MessageContext::new(
        "test",
        "test",
        StubTrigger::null().shared(),
        DateTimeImmutable::now(),
        None,
    );
    let provider = CallbackMessageProvider::new(|_| Messages::List(Vec::new()), "", "");
    let messages = provider.get_messages(&context);
    assert!(!messages.is_generator());
    assert!(messages.collect().is_empty());
    assert_eq!(provider.get_id(), "");

    let provider = CallbackMessageProvider::new(|_| Messages::List(vec![std_class()]), "", "");
    let messages = provider.get_messages(&context).collect();
    // assertEquals([new \stdClass()], ...)
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].class(), "stdClass");
    assert!(messages[0].properties().is_empty());
    assert_eq!(provider.get_id(), "");

    let provider = CallbackMessageProvider::new(
        |_| Messages::Generator(Box::new(std::iter::once_with(std_class))),
        "foo",
        "bar",
    );
    assert!(provider.get_messages(&context).is_generator());
    assert_eq!(provider.get_id(), "foo");
    assert_eq!(provider.to_php_string().as_deref(), Some("bar"));
}
