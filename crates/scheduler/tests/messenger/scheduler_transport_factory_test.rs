//! Port of Tests/Messenger/SchedulerTransportFactoryTest.php.
//!
//! Upstream: symfony/scheduler Tests/Messenger/SchedulerTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_scheduler::exception::{Class, Error};
use php2rs_rustfony_scheduler::generator::MessageGenerator;
use php2rs_rustfony_scheduler::messenger::{
    ScheduleProviders, SchedulerTransport, SchedulerTransportFactory,
};
use php2rs_rustfony_scheduler::{RecurringMessage, ScheduleProviderInterface};
use symfony_clock::{MockClock, SharedClock};
use symfony_messenger::container::ServiceMap;

use crate::support::{SomeScheduleProvider, StubTrigger, object};

fn mock_clock() -> SharedClock {
    Arc::new(
        MockClock::new(
            php2rs_compatibility_tools::date::DateTimeImmutable::now(),
            None,
        )
        .unwrap(),
    )
}

/// What `assertEquals()` compares of two transports: the generator's
/// name, its schedule's messages and its clock.
fn describe(transport: &SchedulerTransport) -> (String, Vec<String>, usize) {
    transport.with_message_generator(|generator| {
        let generator = (generator as &mut dyn Any)
            .downcast_mut::<MessageGenerator>()
            .unwrap();
        let ids = generator
            .get_schedule()
            .get_recurring_messages()
            .iter()
            .map(RecurringMessage::get_id)
            .collect();
        (
            generator.name().to_owned(),
            ids,
            Arc::as_ptr(generator.clock()).cast::<()>() as usize,
        )
    })
}

fn providers(entries: Vec<(&str, Arc<dyn ScheduleProviderInterface>)>) -> ScheduleProviders {
    let mut map = ServiceMap::default();
    for (id, provider) in entries {
        map.set(id, provider);
    }
    Arc::new(map)
}

fn make_transport_factory_with_stubs() -> SchedulerTransportFactory {
    SchedulerTransportFactory::new(
        providers(vec![(
            "default",
            Arc::new(SomeScheduleProvider::new(Vec::new())),
        )]),
        Some(mock_clock()),
        Some(false),
    )
}

fn assert_invalid_argument(error: &Error, message: &str) {
    assert_eq!(&Class::InvalidArgument, error.class());
    assert_eq!(message, error.message());
}

#[test]
fn testCreateTransport() {
    let trigger = StubTrigger::null().shared();
    let clock = mock_clock();

    let default_recurring_message =
        RecurringMessage::trigger(Arc::clone(&trigger), object("default"));
    let custom_recurring_message = RecurringMessage::trigger(trigger, object("custom"));

    let default = SchedulerTransport::new(
        Box::new(MessageGenerator::new(
            Arc::new(SomeScheduleProvider::new(vec![
                default_recurring_message.clone(),
            ])),
            "default",
            Some(Arc::clone(&clock)),
            None,
        )),
        Some(false),
    );
    let custom = SchedulerTransport::new(
        Box::new(MessageGenerator::new(
            Arc::new(SomeScheduleProvider::new(vec![
                custom_recurring_message.clone(),
            ])),
            "custom",
            Some(Arc::clone(&clock)),
            None,
        )),
        Some(false),
    );

    let factory = SchedulerTransportFactory::new(
        providers(vec![
            (
                "default",
                Arc::new(SomeScheduleProvider::new(vec![default_recurring_message])),
            ),
            (
                "custom",
                Arc::new(SomeScheduleProvider::new(vec![custom_recurring_message])),
            ),
        ]),
        Some(clock),
        Some(false),
    );

    assert_eq!(
        describe(&default),
        describe(&factory.create("schedule://default").unwrap())
    );
    assert_eq!(
        describe(&custom),
        describe(&factory.create("schedule://custom").unwrap())
    );
}

#[test]
fn testInvalidDsn() {
    let factory = make_transport_factory_with_stubs();

    assert_invalid_argument(
        &factory.create("schedule://#wrong").unwrap_err(),
        "The given Schedule DSN \"schedule://#wrong\" is invalid.",
    );
}

#[test]
fn testNoName() {
    let factory = make_transport_factory_with_stubs();

    assert_invalid_argument(
        &factory.create("schedule://").unwrap_err(),
        "The Schedule DSN must contains a name, e.g. \"schedule://default\".",
    );
}

#[test]
fn testNotFound() {
    let factory = make_transport_factory_with_stubs();

    assert_invalid_argument(
        &factory.create("schedule://not-exists").unwrap_err(),
        "The schedule \"not-exists\" is not found.",
    );
}

#[test]
fn testSupports() {
    use symfony_messenger::transport::TransportFactoryInterface;

    let factory = make_transport_factory_with_stubs();
    let options = PhpArray::new();

    assert!(factory.supports("schedule://", &options));
    assert!(factory.supports("schedule://name", &options));
    assert!(!factory.supports("", &options));
    assert!(!factory.supports("string", &options));
}
