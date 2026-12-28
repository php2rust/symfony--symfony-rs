//! Upstream: symfony/notifier Tests/Transport/NullTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::transport::{
    Dsn, NullTransport, NullTransportFactory, TransportFactoryInterface,
};
use rstest::{fixture, rstest};
use symfony_event_dispatcher::EventDispatcher;

#[fixture]
fn null_transport_factory() -> NullTransportFactory {
    NullTransportFactory::new(Some(Arc::new(EventDispatcher::new())))
}

#[rstest]
fn testCreateThrowsUnsupportedSchemeException(null_transport_factory: NullTransportFactory) {
    let error = null_transport_factory
        .create(&Dsn::new("foo://localhost").expect("dsn"))
        .err()
        .expect("UnsupportedSchemeException");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\UnsupportedSchemeException"));
}

#[rstest]
fn testCreate(null_transport_factory: NullTransportFactory) {
    let transport = null_transport_factory
        .create(&Dsn::new("null://null").expect("dsn"))
        .expect("transport");
    assert!((&*transport as &dyn std::any::Any).is::<NullTransport>());
}
