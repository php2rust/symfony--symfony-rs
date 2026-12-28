//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Tests\Middleware\AddFifoStampTest.php.
//!
//! The test messages implement upstream's interfaces as PHP classes do:
//! `instance_of()` names the interface and `call_method()` answers its
//! getter.
//!
//! Upstream: symfony/amazon-sqs-messenger Tests/Middleware/AddFifoStampTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_amazon_sqs_messenger::middleware::AddFifoStampMiddleware;
use php2rs_rustfony_amazon_sqs_messenger::transport::AmazonSqsFifoStamp;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{
    Middleware, MiddlewareInterface, StackInterface, StackMiddleware,
};

const GROUP_AWARE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\MessageGroupAwareInterface";
const DEDUPLICATION_AWARE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\MessageDeduplicationAwareInterface";

/// A test message: its class, and the ids its getters give.
#[derive(Debug)]
struct TestMessage {
    class: &'static str,
    message_group_id: Option<&'static str>,
    message_deduplication_id: Option<&'static str>,
}

impl PhpObject for TestMessage {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        (class == GROUP_AWARE && self.message_group_id.is_some())
            || (class == DEDUPLICATION_AWARE && self.message_deduplication_id.is_some())
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let id = match name.to_ascii_lowercase().as_str() {
            "getmessagegroupid" => self.message_group_id,
            "getmessagededuplicationid" => self.message_deduplication_id,
            _ => return None,
        }?;
        Some(Ok(Value::from(id)))
    }
}

/// `new WithMessageGroupIdMessage($messageGroupId)` and the other test
/// classes.
fn message(
    class: &'static str,
    message_group_id: Option<&'static str>,
    message_deduplication_id: Option<&'static str>,
) -> Object {
    Arc::new(TestMessage {
        class,
        message_group_id,
        message_deduplication_id,
    })
}

/// The next middleware of `getStackMock()`: returns the envelope.
struct Next;

impl MiddlewareInterface for Next {
    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        Ok(envelope)
    }
}

/// `$this->getStackMock()`.
fn get_stack_mock() -> StackMiddleware {
    StackMiddleware::of(Arc::new(Next) as Middleware)
}

fn handle(message: Object) -> Envelope {
    let middleware = AddFifoStampMiddleware::new();
    let envelope = Envelope::new(message, Vec::new());
    middleware.handle(envelope, &get_stack_mock()).unwrap()
}

#[test]
fn testAddStampWithGroupIdOnly() {
    let final_envelope = handle(message("WithMessageGroupIdMessage", Some("groupId"), None));
    let stamp = final_envelope
        .last_of::<AmazonSqsFifoStamp>(AmazonSqsFifoStamp::CLASS)
        .expect("an AmazonSqsFifoStamp");
    assert_eq!(Some("groupId"), stamp.get_message_group_id());
    assert_eq!(None, stamp.get_message_deduplication_id());
}

#[test]
fn testHandleWithDeduplicationIdOnly() {
    let final_envelope = handle(message(
        "WithMessageDeduplicationIdMessage",
        None,
        Some("deduplicationId"),
    ));
    let stamp = final_envelope
        .last_of::<AmazonSqsFifoStamp>(AmazonSqsFifoStamp::CLASS)
        .expect("an AmazonSqsFifoStamp");
    assert_eq!(
        Some("deduplicationId"),
        stamp.get_message_deduplication_id()
    );
    assert_eq!(None, stamp.get_message_group_id());
}

#[test]
fn testHandleWithGroupIdAndDeduplicationId() {
    let final_envelope = handle(message(
        "WithMessageDeduplicationIdAndMessageGroupIdMessage",
        Some("my_group"),
        Some("my_random_id"),
    ));
    let stamp = final_envelope
        .last_of::<AmazonSqsFifoStamp>(AmazonSqsFifoStamp::CLASS)
        .expect("an AmazonSqsFifoStamp");
    assert_eq!(Some("my_random_id"), stamp.get_message_deduplication_id());
    assert_eq!(Some("my_group"), stamp.get_message_group_id());
}

#[test]
fn testHandleWithoutId() {
    let final_envelope = handle(message("WithoutIdMessage", None, None));
    assert!(final_envelope.last(AmazonSqsFifoStamp::CLASS).is_none());
}
