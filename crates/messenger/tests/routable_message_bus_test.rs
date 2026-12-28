//! Upstream: symfony/messenger Tests/RoutableMessageBusTest.php

use std::sync::Arc;

use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::exception::ExceptionClass;
use php2rs_rustfony_messenger::stamp::{BusNameStamp, DelayStamp, stamp};
use php2rs_rustfony_messenger::{Envelope, MessageBusInterface, RoutableMessageBus};

type BusMap = ServiceMap<dyn MessageBusInterface>;

use crate::support::{MockBus, envelopes_equal, std_class};

#[test]
fn testItRoutesToTheCorrectBus() {
    let envelope = Envelope::new(std_class(), vec![stamp(BusNameStamp::new("foo_bus"))]);
    let bus1 = MockBus::returning(envelope.clone());
    let bus2 = MockBus::returning(envelope.clone());
    let container = ServiceMap(vec![(
        "foo_bus".to_owned(),
        Arc::clone(&bus2) as Arc<dyn MessageBusInterface>,
    )]);
    let delay = stamp(DelayStamp::new(5));

    let routable_bus = RoutableMessageBus::new(Arc::new(container), None);
    let returned = routable_bus
        .dispatch(envelope.clone().into_object(), vec![Arc::clone(&delay)])
        .unwrap();

    assert!(envelopes_equal(&envelope, &returned));
    assert_eq!(0, bus1.calls());
    let calls = bus2.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(envelopes_equal(
        &envelope,
        calls[0].0.downcast_ref::<Envelope>().unwrap()
    ));
    assert!(Arc::ptr_eq(&delay, &calls[0].1[0]));
}

#[test]
fn testItRoutesToDefaultBus() {
    let envelope = Envelope::new(std_class(), vec![]);
    let delay = stamp(DelayStamp::new(5));
    let default_bus = MockBus::returning(envelope.clone());

    let routable_bus = RoutableMessageBus::new(
        Arc::new(BusMap::default()),
        Some(Arc::clone(&default_bus) as Arc<dyn MessageBusInterface>),
    );
    let returned = routable_bus
        .dispatch(envelope.clone().into_object(), vec![Arc::clone(&delay)])
        .unwrap();

    assert!(envelopes_equal(&envelope, &returned));
    let calls = default_bus.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    assert!(Arc::ptr_eq(&delay, &calls[0].1[0]));
}

#[test]
fn testItExceptionOnBusNotFound() {
    let envelope = Envelope::new(std_class(), vec![stamp(BusNameStamp::new("my_cool_bus"))]);
    let routable_bus = RoutableMessageBus::new(Arc::new(BusMap::default()), None);
    let error = routable_bus
        .dispatch(envelope.into_object(), vec![])
        .unwrap_err();
    assert!(error.is_a(&ExceptionClass::InvalidArgument.class()));
    assert_eq!(error.message(), "Bus named \"my_cool_bus\" does not exist.");
}

#[test]
fn testItExceptionOnDefaultBusNotFound() {
    let envelope = Envelope::new(std_class(), vec![]);
    let routable_bus = RoutableMessageBus::new(Arc::new(BusMap::default()), None);
    let error = routable_bus
        .dispatch(envelope.into_object(), vec![])
        .unwrap_err();
    assert!(error.is_a(&ExceptionClass::InvalidArgument.class()));
    assert_eq!(
        error.message(),
        "Envelope is missing a BusNameStamp and no fallback message bus is configured on RoutableMessageBus."
    );
}
