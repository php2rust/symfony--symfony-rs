//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpReceivedStampTest.php.
//!
//! `assertSame()` of the envelope: the stamp keeps the envelope it was
//! given, so it equals it field by field.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpReceivedStampTest.php

use php2rs_rustfony_amqp_messenger::ext_amqp::AmqpEnvelope;
use php2rs_rustfony_amqp_messenger::transport::AmqpReceivedStamp;

#[test]
fn testStamp() {
    let amqp_envelope = AmqpEnvelope {
        delivery_tag: Some(7),
        ..AmqpEnvelope::default()
    };

    let stamp = AmqpReceivedStamp::new(amqp_envelope.clone(), "queueName");

    assert_eq!(&amqp_envelope, stamp.get_amqp_envelope());
    assert_eq!("queueName", stamp.get_queue_name());
}
