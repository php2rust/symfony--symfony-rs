//! Upstream: symfony/messenger Tests/HandlerTransportIntegrationTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_messenger::MessageBusInterface;
use php2rs_rustfony_messenger::attribute::AsMessageHandler;
use php2rs_rustfony_messenger::dependency_injection::MessengerPass;
use php2rs_rustfony_messenger::dependency_injection::services::{
    HandlerObject, TransportObject, bus_of, register_classes, transport_of,
};
use php2rs_rustfony_messenger::event_listener::StopWorkerOnMessageLimitListener;
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{Pass, PassType, ServiceLocatorTagPass};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};
use symfony_event_dispatcher::EventDispatcher;

use crate::harness::{run_worker, subscribe};
use crate::messenger_pass_test::{as_message_handler, handler, map, register_configurator, s};
use crate::support::{DUMMY_MESSAGE, dummy_message};

const IN_MEMORY_TRANSPORT: &str =
    "Symfony\\Component\\Messenger\\Transport\\InMemory\\InMemoryTransport";
const RECEIVER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Receiver\\ReceiverInterface";
const HANDLER_BOUND_TO_TRANSPORT_A: &str =
    "Symfony\\Component\\Messenger\\Tests\\HandlerBoundToTransportA";
const HANDLER_BOUND_TO_TRANSPORT_B: &str =
    "Symfony\\Component\\Messenger\\Tests\\HandlerBoundToTransportB";
const UNBOUND_HANDLER: &str = "Symfony\\Component\\Messenger\\Tests\\UnboundHandler";

const HANDLERS: [(&str, &[(&str, &str)]); 3] = [
    (HANDLER_BOUND_TO_TRANSPORT_A, &[("transport", "a")]),
    (HANDLER_BOUND_TO_TRANSPORT_B, &[("transport", "b")]),
    (UNBOUND_HANDLER, &[]),
];

/// `RecordingHandler::$calls`.
type Calls = Arc<Mutex<Vec<&'static str>>>;

/// The transports `a` and `b`, by the order in which the container makes
/// them, and the handlers of the test.
fn registry(calls: &Calls) -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    registry.add_class(ClassMetadata::interface(RECEIVER_INTERFACE));
    registry.add_class(ClassMetadata::class(DUMMY_MESSAGE));
    registry.add_class(ClassMetadata::class(AsMessageHandler::CLASS));
    registry.add_class(
        ClassMetadata::class(IN_MEMORY_TRANSPORT)
            .with_interfaces(&[RECEIVER_INTERFACE])
            .with_constructor(|_| {
                Ok(TransportObject::value(Arc::new(InMemoryTransport::new(
                    None, None,
                ))))
            }),
    );
    for (class, attribute) in HANDLERS {
        let calls = Arc::clone(calls);
        let attribute: Vec<_> = attribute
            .iter()
            .map(|(name, value)| (*name, s(value)))
            .collect();
        registry.add_class(ClassMetadata {
            attributes: vec![as_message_handler(&attribute)],
            ..handler(class, DUMMY_MESSAGE).with_constructor(move |_| {
                let calls = Arc::clone(&calls);
                Ok(HandlerObject::value(
                    class,
                    Arc::new(move |_| {
                        calls.lock().unwrap().push(class);
                        Ok(Value::Null)
                    }),
                ))
            })
        });
    }
    registry
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

fn container(calls: &Calls) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry(calls)));
    let empty = || Value::Array(PhpArray::new());
    container
        .register(
            "message_bus",
            Some("Symfony\\Component\\Messenger\\MessageBus"),
        )
        .unwrap()
        .set_public(true)
        .add_tag("messenger.bus", PhpArray::new())
        .set_argument(0, empty());
    container
        .set_parameter(
            "message_bus.middleware",
            Value::Array(PhpArray::list(
                ["send_message", "handle_message"].map(|id| Value::Array(map(&[("id", s(id))]))),
            )),
        )
        .unwrap();
    for (id, class, argument) in [
        (
            "messenger.middleware.send_message",
            "SendMessageMiddleware",
            reference("messenger.senders_locator"),
        ),
        (
            "messenger.middleware.handle_message",
            "HandleMessageMiddleware",
            Value::Null,
        ),
    ] {
        container
            .register(
                id,
                Some(&format!(
                    "Symfony\\Component\\Messenger\\Middleware\\{class}"
                )),
            )
            .unwrap()
            .set_abstract(true)
            .set_argument(0, argument);
    }
    let mut senders = PhpArray::new();
    for alias in ["a", "b"] {
        let id = format!("messenger.transport.{alias}");
        container
            .register(&id, Some(IN_MEMORY_TRANSPORT))
            .unwrap()
            .set_public(true)
            .add_tag("messenger.receiver", map(&[("alias", s(alias))]));
        senders.insert(Key::from(alias), reference(&id));
    }
    container
        .register(
            "messenger.receiver_locator",
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )
        .unwrap()
        .set_argument(0, empty())
        .add_tag("container.service_locator", PhpArray::new());
    let senders = ServiceLocatorTagPass::register(&mut container, &senders, None).unwrap();
    container
        .register(
            "messenger.senders_locator",
            Some("Symfony\\Component\\Messenger\\Transport\\Sender\\SendersLocator"),
        )
        .unwrap()
        .set_arguments(PhpArray::list([empty(), Value::from(senders)]));
    register_configurator(&mut container);
    for (class, _) in HANDLERS {
        container
            .register(class, Some(class))
            .unwrap()
            .set_autoconfigured(true);
    }
    container
        .add_compiler_pass(
            Pass::new(MessengerPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();
    container
}

#[test]
fn testHandlersReceiveMessagesFromTheirDeclaredTransportOnly() {
    let calls = Calls::default();
    let container = Arc::new(Mutex::new(container(&calls)));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));
    let service = |id: &str| {
        container
            .lock()
            .unwrap()
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    };
    let bus: Arc<dyn MessageBusInterface> = bus_of(&service("message_bus")).unwrap();
    let transport_a = transport_of(&service("messenger.transport.a")).unwrap();
    let transport_b = transport_of(&service("messenger.transport.b")).unwrap();

    bus.dispatch(dummy_message("Hello"), Vec::new()).unwrap();

    // a message is received again only from the transport that it was sent to: the transport has one message
    assert_eq!(1, transport_a.get(None).unwrap().len());
    assert_eq!(1, transport_b.get(None).unwrap().len());
    assert_eq!(0, calls.lock().unwrap().len());

    let consume = |name: &str, transport| {
        let dispatcher = Arc::new(EventDispatcher::new());
        subscribe(
            &dispatcher,
            StopWorkerOnMessageLimitListener::new(1, None).unwrap(),
        );
        run_worker(name, transport, Arc::clone(&bus), &dispatcher, None);
    };

    consume("a", transport_a);

    assert_eq!(
        vec![HANDLER_BOUND_TO_TRANSPORT_A, UNBOUND_HANDLER],
        *calls.lock().unwrap()
    );

    consume("b", transport_b);

    assert_eq!(
        vec![
            HANDLER_BOUND_TO_TRANSPORT_A,
            UNBOUND_HANDLER,
            HANDLER_BOUND_TO_TRANSPORT_B,
            UNBOUND_HANDLER
        ],
        *calls.lock().unwrap()
    );
}
