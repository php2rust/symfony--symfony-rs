//! Upstream: symfony/notifier Tests/TransportTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_notifier::Transport;
use php2rs_rustfony_notifier::transport::NullTransportFactory;
use rstest::rstest;
use symfony_event_dispatcher::EventDispatcher;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

#[rstest]
#[case::without_dispatcher(None)]
#[case::with_dispatcher(Some(Arc::new(EventDispatcher::new()) as Arc<dyn EventDispatcherInterface>))]
fn testDefaultFactories(#[case] dispatcher: Option<Arc<dyn EventDispatcherInterface>>) {
    // FACTORY_CLASSES filtered by class_exists(): no bridge is ported, so
    // only NullTransportFactory is left (with or without an HTTP client).
    let factories = Transport::default_factories(dispatcher);

    assert_eq!(1, factories.len());
    assert!((&*factories[0] as &dyn Any).is::<NullTransportFactory>());
}

#[test]
fn testFromDsnWithUnsupportedScheme() {
    let error = Transport::from_dsn("unsupported://default", None)
        .err()
        .expect("UnsupportedSchemeException");

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\UnsupportedSchemeException"));
    assert_eq!(
        "The \"unsupported\" scheme is not supported.",
        error.message()
    );
}

/// `fromDsnWithSeveralDsnsProvider()`.
#[rstest]
#[case("null://null || null://null", "null || null")]
#[case("null://null && null://null", "null && null")]
fn testFromDsnWithSeveralDsns(#[case] dsn: &str, #[case] expected: &str) {
    let transport = Transport::from_dsn(dsn, None).unwrap();

    assert_eq!(expected, transport.to_string());
}
