//! Upstream: symfony/messenger Tests/EventListener/ResetServicesListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::value::PhpObject;
use php_value::{PhpArray, Thrown, Value};
use symfony_dependency_injection::ServicesResetter;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_messenger::event::{WorkerRunningEvent, WorkerStoppedEvent};
use symfony_messenger::event_listener::ResetServicesListener;

use crate::support::plain_worker;

/// `createMock(ResetInterface::class)`: counts the `reset()` calls.
#[derive(Debug, Default)]
pub struct MockResettable {
    resets: AtomicUsize,
}

impl MockResettable {
    pub fn resets(&self) -> usize {
        self.resets.load(Ordering::SeqCst)
    }
}

impl PhpObject for MockResettable {
    fn class(&self) -> &'static str {
        "MockObject_ResetInterface"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["reset".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "reset").then(|| {
            self.resets.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Null)
        })
    }
}

/// `new ServicesResetter(new \ArrayIterator(['foo' => $service]), ['foo'
/// => 'reset'])`.
fn services_resetter(service: &Arc<MockResettable>) -> Arc<ServicesResetter> {
    Arc::new(ServicesResetter::new(
        RewindableGenerator::from_pairs(vec![(
            Value::from("foo"),
            Value::Object(Arc::clone(service) as Arc<dyn PhpObject>),
        )]),
        vec![("foo".to_owned(), vec!["reset".to_owned()])],
        None,
    ))
}

#[test]
fn testResetServices() {
    for should_reset in [true, false] {
        let resettable_service = Arc::new(MockResettable::default());
        let services_resetter = services_resetter(&resettable_service);

        let event = WorkerRunningEvent::new(plain_worker(), !should_reset);

        let reset_listener = ResetServicesListener::new(services_resetter);
        reset_listener.reset_services(&event).unwrap();

        assert_eq!(usize::from(should_reset), resettable_service.resets());
    }
}

#[test]
fn testResetServicesAtStop() {
    let resettable_service = Arc::new(MockResettable::default());
    let services_resetter = services_resetter(&resettable_service);

    let event = WorkerStoppedEvent::new(plain_worker());

    let reset_listener = ResetServicesListener::new(services_resetter);
    reset_listener.reset_services_at_stop(&event).unwrap();

    assert_eq!(1, resettable_service.resets());
}
