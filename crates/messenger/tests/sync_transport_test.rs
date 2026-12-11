//! Upstream: symfony/messenger Tests/Transport/Sync/SyncTransportTest.php Tests/Transport/Sync/SyncTransportFactoryTest.php

use std::sync::{Arc, Mutex};

use php_value::{Object, PhpArray};
use symfony_messenger::exception::Result;
use symfony_messenger::stamp::{ReceivedStamp, Stamp};
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::sync::{SyncTransport, SyncTransportFactory};
use symfony_messenger::transport::{TransportFactoryInterface, transport_is};
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface};

use crate::support::{StubSerializer, std_class};

/// `createMock(MessageBusInterface::class)` with `dispatch` called once
/// with an envelope, `willReturnArgument(0)`.
#[derive(Default)]
struct EchoBus {
    calls: Mutex<Vec<Object>>,
}

impl MessageBusInterface for EchoBus {
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        assert_eq!(Envelope::CLASS, message.class());
        self.calls.lock().unwrap().push(Arc::clone(&message));
        Ok(Envelope::wrap(message, stamps))
    }
}

#[test]
fn testSend() {
    let bus = Arc::new(EchoBus::default());
    let message = std_class();
    let envelope = Envelope::new(Arc::clone(&message), Vec::new());
    let transport = SyncTransport::new(Arc::clone(&bus) as Arc<dyn MessageBusInterface>);
    let envelope = transport.send(envelope).unwrap();

    assert_eq!(1, bus.calls.lock().unwrap().len());
    assert!(Arc::ptr_eq(&message, envelope.get_message()));
    assert!(envelope.last(ReceivedStamp::CLASS).is_some());
}

#[test]
fn testCreateTransport() {
    let serializer = StubSerializer::unused();
    let factory = SyncTransportFactory::new(Arc::new(MessageBus::new(Vec::new())));
    let transport = factory
        .create_transport("sync://", &PhpArray::new(), serializer)
        .unwrap();
    assert!(transport_is::<SyncTransport>(&transport));
}
