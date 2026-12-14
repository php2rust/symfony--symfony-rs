//! Port of Tests/Messenger/SchedulerTransportTest.php.
//!
//! Upstream: symfony/scheduler Tests/Messenger/SchedulerTransportTest.php

use std::sync::Arc;

use php_date::{DateTimeImmutable, DateTimeZone};
use php_value::Object;
use symfony_messenger::Envelope;
use symfony_messenger::redispatch_message::{RedispatchMessage, TransportNames};
use symfony_messenger::stamp::stamp_as;
use symfony_messenger::transport::receiver::ReceiverInterface;
use symfony_messenger::transport::sender::SenderInterface;
use symfony_scheduler::exception::Result;
use symfony_scheduler::generator::{MessageContext, MessageGeneratorInterface};
use symfony_scheduler::messenger::{ScheduledStamp, SchedulerThrowable, SchedulerTransport};

use crate::support::{StubTrigger, object, std_class};

/// A `MessageGeneratorInterface` stub: `getMessages()` gives `items()`.
struct StubGenerator(Box<dyn Fn() -> Vec<(MessageContext, Object)> + Send>);

impl MessageGeneratorInterface for StubGenerator {
    fn messages(&mut self) -> Box<dyn Iterator<Item = Result<(MessageContext, Object)>> + '_> {
        Box::new((self.0)().into_iter().map(Ok))
    }
}

fn empty_generator() -> StubGenerator {
    StubGenerator(Box::new(Vec::new))
}

fn scheduled_stamp(envelope: &Envelope) -> ScheduledStamp {
    let stamp = envelope
        .last(ScheduledStamp::CLASS)
        .expect("a ScheduledStamp");
    stamp_as::<ScheduledStamp>(&stamp).unwrap().clone()
}

#[test]
fn testGetFromIterator() {
    let messages = [object("first"), object("second")];
    let generated = messages.clone();
    let generator = StubGenerator(Box::new(move || {
        let trigger = StubTrigger::null().shared();
        let triggered_at = DateTimeImmutable::new(
            "2020-02-20T02:00:00",
            Some(&DateTimeZone::new("UTC").unwrap()),
        )
        .unwrap();
        vec![
            (
                MessageContext::new(
                    "default",
                    "id1",
                    Arc::clone(&trigger),
                    triggered_at.clone(),
                    None,
                ),
                Arc::clone(&generated[0]),
            ),
            (
                MessageContext::new("default", "id2", trigger, triggered_at, None),
                Arc::clone(&generated[1]),
            ),
        ]
    }));
    let transport = SchedulerTransport::new(Box::new(generator));

    let envelopes = transport.get(None).unwrap();
    let mut remaining = messages.to_vec();
    for (i, envelope) in envelopes.iter().enumerate() {
        let stamp = scheduled_stamp(envelope);
        assert!(Arc::ptr_eq(&remaining.remove(0), envelope.get_message()));
        assert_eq!("default", stamp.message_context.name);
        assert_eq!(format!("id{}", i + 1), stamp.message_context.id);
    }

    assert!(remaining.is_empty());
}

#[test]
fn testAddsStampToInnerRedispatchMessageEnvelope() {
    let generator = StubGenerator(Box::new(|| {
        vec![(
            MessageContext::new(
                "default",
                "id",
                StubTrigger::null().shared(),
                DateTimeImmutable::now(),
                None,
            ),
            RedispatchMessage::new(
                std_class(),
                TransportNames::List(vec!["transport".to_owned()]),
            )
            .into_object(),
        )]
    }));
    let envelopes = SchedulerTransport::new(Box::new(generator))
        .get(None)
        .unwrap();

    let redispatch = RedispatchMessage::of(envelopes[0].get_message()).unwrap();
    let inner = redispatch.envelope.downcast_ref::<Envelope>().unwrap();
    let stamp = inner.last(ScheduledStamp::CLASS).unwrap();

    assert!(Arc::ptr_eq(
        &stamp,
        &envelopes[0].last(ScheduledStamp::CLASS).unwrap()
    ));
    let stamp = stamp_as::<ScheduledStamp>(&stamp).unwrap();
    assert_eq!("default", stamp.message_context.name);
    assert_eq!("id", stamp.message_context.id);
}

#[test]
fn testAckIgnored() {
    let transport = SchedulerTransport::new(Box::new(empty_generator()));

    transport
        .ack(&Envelope::new(std_class(), Vec::new()))
        .unwrap();
}

#[test]
fn testRejectException() {
    let transport = SchedulerTransport::new(Box::new(empty_generator()));

    transport
        .reject(&Envelope::new(std_class(), Vec::new()))
        .unwrap();
}

#[test]
fn testSendException() {
    let transport = SchedulerTransport::new(Box::new(empty_generator()));

    let error = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap_err();
    assert!(
        SchedulerThrowable::error_of(&error)
            .instance_of("Symfony\\Component\\Scheduler\\Exception\\LogicException")
    );
}
