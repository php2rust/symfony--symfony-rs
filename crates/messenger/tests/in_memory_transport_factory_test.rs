//! Upstream: symfony/messenger Tests/Transport/InMemory/InMemoryTransportFactoryTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::stamp::{TransportMessageIdStamp, TrustStamp, stamp};
use php2rs_rustfony_messenger::transport::in_memory::{
    InMemoryTransport, InMemoryTransportFactory,
};
use php2rs_rustfony_messenger::transport::{TransportFactoryInterface, transport_is};

use crate::support::{StubSerializer, dummy_message, envelope_lists_equal, envelopes_equal};

fn factory() -> InMemoryTransportFactory {
    InMemoryTransportFactory::new(None)
}

fn provide_dsn() -> Vec<(&'static str, &'static str, bool)> {
    vec![
        ("Supported", "in-memory://foo", true),
        ("Serialize enabled", "in-memory://?serialize=true", true),
        ("Serialize disabled", "in-memory://?serialize=false", true),
        ("Unsupported", "amqp://bar", false),
    ]
}

#[test]
fn testSupports() {
    for (name, dsn, expected) in provide_dsn() {
        assert_eq!(
            expected,
            factory().supports(dsn, &PhpArray::new()),
            "{name}: InMemoryTransportFactory::supports returned unexpected result."
        );
    }
}

#[test]
fn testCreateTransport() {
    let serializer = StubSerializer::unused();

    let transport = factory()
        .create_transport("in-memory://", &PhpArray::new(), serializer)
        .unwrap();
    assert!(transport_is::<InMemoryTransport>(&transport));
}

#[test]
fn testCreateTransportWithoutSerializer() {
    let serializer = StubSerializer::new(
        |_| panic!("encode() was not expected to be called"),
        |_| panic!("decode() was not expected to be called"),
    );
    let transport = factory()
        .create_transport("in-memory://?serialize=false", &PhpArray::new(), serializer)
        .unwrap();
    let message = Envelope::wrap(dummy_message("Hello."), Vec::new());
    transport.send(message.clone()).unwrap();

    assert!(envelope_lists_equal(
        &[message.with([
            stamp(TransportMessageIdStamp::new(Value::Int(1))),
            stamp(TrustStamp::trusted())
        ])],
        &transport.get(None).unwrap()
    ));
}

#[test]
fn testCreateTransportWithSerializer() {
    let message = Envelope::wrap(dummy_message("Hello."), Vec::new());
    let expected = message.with_stamp(TransportMessageIdStamp::new(Value::Int(1)));
    let serializer = StubSerializer::new(
        move |envelope| {
            assert!(envelopes_equal(&expected, envelope));
            Ok(PhpArray::new())
        },
        |_| panic!("decode() was not expected to be called"),
    );
    let transport = factory()
        .create_transport(
            "in-memory://?serialize=true",
            &PhpArray::new(),
            serializer.clone(),
        )
        .unwrap();
    transport.send(message).unwrap();
    assert_eq!(1, serializer.encoded());
}

#[test]
fn testResetCreatedTransports() {
    let factory = factory();
    let transport = factory
        .create_transport("in-memory://", &PhpArray::new(), StubSerializer::unused())
        .unwrap();
    transport
        .send(Envelope::wrap(dummy_message("Hello."), Vec::new()))
        .unwrap();

    assert_eq!(1, transport.get(None).unwrap().len());
    factory.reset();
    assert_eq!(0, transport.get(None).unwrap().len());
}
