//! Upstream: symfony/mailer Tests/Transport/NullTransportFactoryTest.php
//! (and the tests of Test/AbstractTransportFactoryTestCase.php)

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_mailer::transport::{
    AbstractTransportFactory, Dsn, NullTransport, NullTransportFactory, TransportFactoryInterface,
};
use psr_log::NullLogger;

fn dsn(scheme: &str, host: &str) -> Dsn {
    Dsn::new(scheme, host, None, None, None, PhpArray::new())
}

/// `getFactory()`: `new NullTransportFactory(null, new MockHttpClient(),
/// new NullLogger())`.
fn get_factory() -> NullTransportFactory {
    NullTransportFactory::new(AbstractTransportFactory::new(
        None,
        Some(Arc::new(NullLogger)),
    ))
}

#[test]
fn testSupports() {
    assert!(get_factory().supports(&dsn("null", "")));
}

#[test]
fn testCreate() {
    // new NullTransport(null, new NullLogger())
    let transport = get_factory()
        .create(&dsn("null", "null"))
        .expect("a transport");
    let transport: &dyn Any = &*transport;
    let transport = transport
        .downcast_ref::<NullTransport>()
        .expect("a NullTransport");
    assert!(transport.base().dispatcher().is_none());
    assert_eq!("null://", transport.to_string());
}

#[test]
fn testUnsupportedSchemeException() {
    let Err(error) = get_factory().create(&dsn("smtp", "localhost")) else {
        panic!("an unsupported scheme");
    };
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\UnsupportedSchemeException"));
}
