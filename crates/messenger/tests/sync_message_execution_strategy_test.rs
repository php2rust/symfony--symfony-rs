//! Upstream: symfony/messenger Tests/Execution/SyncMessageExecutionStrategyTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Object;
use php2rs_rustfony_messenger::exception::Result;
use php2rs_rustfony_messenger::execution::{
    MessageExecutionStrategyInterface, OnHandled, SyncMessageExecutionStrategy,
};
use php2rs_rustfony_messenger::stamp::{AckStamp, Stamp};
use php2rs_rustfony_messenger::{Envelope, MessageBusInterface};

use crate::support::dummy_message;

/// When the bus acks the envelope: never, during the dispatch, or after it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AckWhen {
    Never,
    During,
    After,
}

struct AckingBus {
    ack: AckWhen,
    envelope: Mutex<Option<Envelope>>,
}

impl MessageBusInterface for AckingBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let envelope = Envelope::wrap(message, stamps);
        match self.ack {
            AckWhen::During => {
                let stamp = envelope.last_of::<AckStamp>(AckStamp::CLASS).unwrap();
                stamp.ack(envelope.clone(), None)?;
            }
            AckWhen::After => *self.envelope.lock().unwrap() = Some(envelope.clone()),
            AckWhen::Never => {}
        }
        Ok(envelope)
    }
}

fn create_bus(ack: AckWhen) -> Arc<AckingBus> {
    Arc::new(AckingBus {
        ack,
        envelope: Mutex::new(None),
    })
}

fn strategy(bus: &Arc<AckingBus>) -> SyncMessageExecutionStrategy {
    SyncMessageExecutionStrategy::new(
        Arc::clone(bus) as Arc<dyn MessageBusInterface>,
        Arc::new(|_, _, _, _| {}),
    )
}

fn noop() -> OnHandled {
    OnHandled::Callable(Arc::new(|_, _, _, _| Ok(())))
}

#[test]
fn testHandledEnvelopeIsReleased() {
    let bus = create_bus(AckWhen::Never);
    let message = dummy_message("Hey");
    let handled_message = Arc::downgrade(&message);
    strategy(&bus)
        .execute(Envelope::new(message, Vec::new()), "transport", &noop())
        .unwrap();
    assert!(handled_message.upgrade().is_none());
}

#[test]
fn testEnvelopeAckedDuringTheDispatchIsReleased() {
    let bus = create_bus(AckWhen::During);
    let message = dummy_message("Hey");
    let handled_message = Arc::downgrade(&message);
    strategy(&bus)
        .execute(Envelope::new(message, Vec::new()), "transport", &noop())
        .unwrap();
    assert!(handled_message.upgrade().is_none());
}

#[test]
fn testEnvelopeAckedAfterTheDispatchIsReleased() {
    let bus = create_bus(AckWhen::After);
    let message = dummy_message("Hey");
    let handled_message = Arc::downgrade(&message);
    strategy(&bus)
        .execute(Envelope::new(message, Vec::new()), "transport", &noop())
        .unwrap();
    let envelope = bus.envelope.lock().unwrap().clone().unwrap();
    envelope
        .last_of::<AckStamp>(AckStamp::CLASS)
        .unwrap()
        .ack(envelope.clone(), None)
        .unwrap();
    drop(envelope);
    *bus.envelope.lock().unwrap() = None;
    assert!(handled_message.upgrade().is_none());
}
