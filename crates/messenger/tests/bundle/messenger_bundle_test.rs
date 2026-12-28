//! Port of MessengerBundleTest.php. `ClassExistsMock` hides the Uid
//! component: here the class registry of the test does not have it.
//!
//! Upstream: symfony/messenger Tests/MessengerBundleTest.php

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use php2rs_compatibility_tools::value::reflection::Visibility;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_messenger::bundle::MessengerBundle;
use php2rs_rustfony_messenger::dependency_injection::services::{
    HandlerObject, MESSAGE_BUS_INTERFACE, MIDDLEWARE_INTERFACE, MiddlewareObject,
    TRANSPORT_FACTORY_INTERFACE, TransportFactoryObject, bus_of, receiver_of, register_classes,
    serializer_of, stamp_header_mapper_value, traceable_bus_of, transport_of,
};
use php2rs_rustfony_messenger::event::WorkerMessageFailedEvent;
use php2rs_rustfony_messenger::event_listener::StopWorkerOnMessageLimitListener;
use php2rs_rustfony_messenger::exception::{
    HandlerFailedException, MessengerException, Result, WrappedExceptions as _, downcast, thrown,
    to_thrown,
};
use php2rs_rustfony_messenger::middleware::{MiddlewareInterface, StackInterface};
use php2rs_rustfony_messenger::redispatch_message::{RedispatchMessage, TransportNames};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, CorrelationStamp, DeduplicateStamp, DispatchAfterCurrentBusStamp,
    ErrorDetailsStamp, HandledStamp, MessageIdStamp, PROPAGATED_STAMP_INTERFACE, ReceivedStamp,
    RedeliveryStamp, STAMP_INTERFACE, SentToFailureTransportStamp, Stamp, StampInterface,
    UnverifiedDecodingFailureStamp, stamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::receiver::ReceiverInterface;
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use php2rs_rustfony_messenger::transport::serialization::class_model::ClassModel;
use php2rs_rustfony_messenger::transport::serialization::{
    PhpSerializer, SerializerInterface, StampHeaderMapperInterface, classes,
};
use php2rs_rustfony_messenger::transport::{
    CloseableTransportInterface, Transport, TransportFactoryInterface, TransportInterface,
};
use php2rs_rustfony_messenger::{Envelope, MessageBusInterface};
use rstest::rstest;
use symfony_bundle_test::{
    TestKernel, assert_instance_of, get, public_aliases, registry as bundle_registry,
};
use symfony_dependency_injection::bundle_support::service::{Service, add_class, argument};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, inline_service};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{ContainerBuilder, Result as ContainerResult};
use symfony_event_dispatcher::EventDispatcher;
use symfony_event_dispatcher::dependency_injection::dispatcher_of;
use symfony_lock::LockInterface as _;
use symfony_lock::dependency_injection::{LOCK_FACTORY, lock_factory_of};

use super::messenger_bundle_extension_test::register_optional_classes;
use crate::harness::{
    DUMMY_COMMAND, causation_id, correlation_id, dummy_command, message_id, message_text,
    run_worker, stamp_values, trust,
};
use crate::support::{
    DUMMY_MESSAGE, DUMMY_MESSAGE_INTERFACE, Plain, SECOND_MESSAGE, THIRD_MESSAGE, dummy_message,
    fixture_message, second_message, third_message,
};

const AS_MESSAGE_HANDLER: &str = "Symfony\\Component\\Messenger\\Attribute\\AsMessageHandler";
const AS_MESSAGE_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Attribute\\AsMessageMiddleware";
const STAMP_HEADER_MAPPER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\StampHeaderMapperInterface";
const FAILING_HANDLER: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\FailingDummyMessageHandler";
const FLOW_CONTEXT_HANDLER: &str = "Symfony\\Component\\Messenger\\Tests\\FlowContextHandler";
const FLOW_DELAYING_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\FlowDelayingMessage";
const FLOW_DELAYED_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\FlowDelayedMessage";
const FLOW_TENANT_STAMP: &str = "Symfony\\Component\\Messenger\\Tests\\FlowTenantStamp";
const FIRST_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Tests\\FirstAttributeMiddleware";
const SECOND_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Tests\\SecondAttributeMiddleware";
const TYPED_BUSES_HANDLER: &str = "Symfony\\Component\\Messenger\\Tests\\TypedBusesHandler";
const AUDITED_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\AuditedMessage";
const AUDITED_DUMMY_MESSAGE: &str = "Symfony\\Component\\Messenger\\Tests\\AuditedDummyMessage";
const TENANT_MAPPER: &str = "Symfony\\Component\\Messenger\\Tests\\TenantStampHeaderMapper";
const CLOSEABLE_FACTORY: &str = "Symfony\\Component\\Messenger\\Tests\\CloseableTransportFactory";
const LOCATOR_TEST_HANDLER: &str =
    "Symfony\\Component\\Messenger\\Tests\\HandlersLocatorTestHandler";
const ID_GENERATOR_KERNEL: &str =
    "Symfony\\Component\\Messenger\\Tests\\TestMessageIdGeneratorKernel";
const IN_MEMORY_STORE: &str = "Symfony\\Component\\Lock\\Store\\InMemoryStore";

const DEFAULT_BUS: (&str, &str) = ("test.messenger.default_bus", "messenger.default_bus");
const SERIALIZER_LOCATOR: (&str, &str) = (
    "test.messenger.transport.serializer_locator",
    "messenger.transport.serializer_locator",
);

/// A shared kernel of these tests.
type Kernel = Arc<symfony_dependency_injection::kernel::AbstractKernel<TestKernel>>;

/// The classes of the tests, without the Uid component.
fn registry_without_uid(register: impl FnOnce(&mut ClassRegistry)) -> Arc<ClassRegistry> {
    crate::php_serializer_test::load_fixtures();
    bundle_registry(|registry| {
        symfony_lock::dependency_injection::register_classes(registry);
        symfony_serializer::dependency_injection::register_classes(registry);
        register_classes(registry);
        register_optional_classes(registry);
        registry.add_class(ClassMetadata::interface(DUMMY_MESSAGE_INTERFACE));
        registry.add_class(ClassMetadata::interface(AUDITED_MESSAGE));
        registry.add_class(
            ClassMetadata::class(DUMMY_MESSAGE).with_interfaces(&[DUMMY_MESSAGE_INTERFACE]),
        );
        for class in [
            DUMMY_COMMAND,
            SECOND_MESSAGE,
            THIRD_MESSAGE,
            FLOW_DELAYING_MESSAGE,
            FLOW_DELAYED_MESSAGE,
        ] {
            registry.add_class(ClassMetadata::class(class));
        }
        register(registry);
    })
}

/// The classes of the tests, with the Uid component.
fn registry(register: impl FnOnce(&mut ClassRegistry)) -> Arc<ClassRegistry> {
    registry_without_uid(|registry| {
        symfony_uid::bundle::services::register_classes(registry);
        register(registry);
    })
}

/// `new $class('test', true, $this->varDir)` with `MessengerBundle`,
/// this configuration and these public aliases.
fn kernel(
    class: &str,
    registry: &Arc<ClassRegistry>,
    config: PhpArray,
    aliases: &'static [(&'static str, &'static str)],
    services: impl Fn(&ContainerConfigurator) -> ContainerResult<()> + Send + Sync + 'static,
) -> TestKernel {
    TestKernel::new(
        &format!("Symfony\\Component\\Messenger\\Tests\\{class}"),
        registry,
        || [Arc::new(MessengerBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        container.extension("messenger", config.clone(), false)?;
        services(container)?;
        public_aliases(container, aliases)
    })
}

/// No service of the kernel's own.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of the other kernels' services"
)]
fn no_services(_container: &ContainerConfigurator) -> ContainerResult<()> {
    Ok(())
}

/// `$container->services()->set($class)->autowire()->autoconfigure()`.
fn autoconfigured(container: &ContainerConfigurator, class: &str) -> ContainerResult<()> {
    let _ = container
        .services()?
        .set(Some(class), None)?
        .autowire(true)?
        .autoconfigure(true)?;
    Ok(())
}

/// `$container->get($id)->dispatch($message, $stamps)`.
fn dispatch_on(kernel: &Kernel, id: &str, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
    let bus = get(kernel, id);
    assert_instance_of(MESSAGE_BUS_INTERFACE, &bus);
    bus_of(&bus).unwrap().dispatch(message, stamps)
}

/// `$container->get('test.messenger.default_bus')->dispatch($message,
/// $stamps)`.
#[track_caller]
fn dispatch(kernel: &Kernel, message: Object, stamps: Vec<Stamp>) -> Envelope {
    dispatch_on(kernel, "test.messenger.default_bus", message, stamps)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
}

/// `$container->get($id)`, an `InMemoryTransport`.
#[track_caller]
fn in_memory(kernel: &Kernel, id: &str) -> Arc<InMemoryTransport> {
    let transport = transport_of(&get(kernel, id)).unwrap();
    (transport as Arc<dyn Any + Send + Sync>)
        .downcast()
        .unwrap()
}

#[track_caller]
fn sent(kernel: &Kernel, id: &str) -> Vec<Envelope> {
    in_memory(kernel, id).get_sent().unwrap()
}

/// `$container->get($locator)->get($id)`.
#[track_caller]
fn located(kernel: &Kernel, locator: &str, id: &str) -> Value {
    let locator = get(kernel, locator);
    let locator = locator.as_object().unwrap();
    locator
        .downcast_ref::<ServiceLocator>()
        .unwrap()
        .get(id)
        .unwrap()
}

fn as_message_handler(arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: AS_MESSAGE_HANDLER.to_owned(),
        arguments,
    }
}

/// `#[AsMessageHandler] public function $name(...$parameters)`.
fn handler_method(name: &str, parameters: &[(&str, &str)]) -> MethodMetadata {
    let parameters = parameters
        .iter()
        .map(|(name, class)| ParameterMetadata::new(name, Some(class)))
        .collect();
    let mut method = MethodMetadata::public(name).with_parameters(parameters);
    method.attributes.push(as_message_handler(PhpArray::new()));
    method
}

const TEST_MESSENGER_ALIASES: &[(&str, &str)] = &[
    DEFAULT_BUS,
    (
        "test.messenger.transport.async",
        "messenger.transport.async",
    ),
];

/// `TestMessengerKernel`.
fn test_messenger_kernel() -> Kernel {
    kernel(
        "TestMessengerKernel",
        &registry(|_| ()),
        php_array![
            "transports" => php_array!["async" => "in-memory://"],
            "routing" => php_array![DUMMY_MESSAGE => "async"],
        ],
        TEST_MESSENGER_ALIASES,
        no_services,
    )
    .boot()
}

#[test]
fn testTheBusRoutesMessagesToTheirTransport() {
    let kernel = test_messenger_kernel();

    let transport = in_memory(&kernel, "test.messenger.transport.async");
    dispatch(&kernel, dummy_message("hello"), vec![]);

    assert_eq!(1, transport.get_sent().unwrap().len());
}

/// `AttributeRecordingMiddleware`: records its class in `$calls`.
struct RecordingMiddleware {
    class: &'static str,
    calls: Arc<Mutex<Vec<&'static str>>>,
}

impl MiddlewareInterface for RecordingMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        self.calls.lock().unwrap().push(self.class);
        stack.next().handle(envelope, stack)
    }
}

#[test]
fn testMiddlewareDeclaredWithTheAttributeRunsInTheOrderOfItsConstraints() {
    let calls = Arc::<Mutex<Vec<_>>>::default();
    let registry = registry(|registry| {
        for (class, arguments) in [
            (
                FIRST_MIDDLEWARE,
                php_array!["bus" => "messenger.bus.default", "after" => SECOND_MIDDLEWARE],
            ),
            (
                SECOND_MIDDLEWARE,
                php_array!["bus" => "messenger.bus.default"],
            ),
        ] {
            let calls = Arc::clone(&calls);
            let mut metadata = ClassMetadata::class(class)
                .with_interfaces(&[MIDDLEWARE_INTERFACE])
                .with_constructor(move |_| {
                    let calls = Arc::clone(&calls);
                    Ok(MiddlewareObject::value(
                        class,
                        Arc::new(RecordingMiddleware { class, calls }),
                    ))
                });
            metadata.attributes.push(AttributeMetadata {
                class: AS_MESSAGE_MIDDLEWARE.to_owned(),
                arguments,
            });
            registry.add_class(metadata);
        }
    });
    let kernel = kernel(
        "TestAttributeMiddlewareKernel",
        &registry,
        php_array![
            "transports" => php_array!["async" => "in-memory://"],
            "routing" => php_array![DUMMY_MESSAGE => "async"],
        ],
        &[DEFAULT_BUS],
        |container| {
            autoconfigured(container, FIRST_MIDDLEWARE)?;
            autoconfigured(container, SECOND_MIDDLEWARE)
        },
    )
    .boot();

    dispatch(&kernel, dummy_message("hello"), vec![]);

    assert_eq!(
        [SECOND_MIDDLEWARE, FIRST_MIDDLEWARE],
        *calls.lock().unwrap().as_slice()
    );
}

/// `TypedBusesHandler`.
struct TypedBusesHandler;

/// A method of `TypedBusesHandler`.
fn call_typed_buses_handler(
    _handler: &TypedBusesHandler,
    name: &str,
    arguments: &[Value],
) -> Option<std::result::Result<Value, Thrown>> {
    match name {
        "onCommand" => Some(Err(Thrown::new(
            "DomainException",
            "The command failed.",
            0,
        ))),
        "onQuery" => {
            let query = arguments[0].as_object().unwrap();
            Some(Ok(Value::from(format!(
                "Handled \"{}\"",
                message_text(query)
            ))))
        }
        "onAudited" => Some(Ok(Value::Null)),
        _ => None,
    }
}

/// `TestTypedBusesKernel`.
fn test_typed_buses_kernel() -> Kernel {
    let registry = registry(|registry| {
        let metadata = ClassMetadata::class(TYPED_BUSES_HANDLER)
            .with_method(handler_method("onCommand", &[("command", DUMMY_COMMAND)]))
            .with_method(handler_method("onQuery", &[("query", DUMMY_MESSAGE)]))
            .with_method(handler_method("onAudited", &[("message", AUDITED_MESSAGE)]))
            .with_constructor(|_| {
                Ok(Service::new(TYPED_BUSES_HANDLER, TypedBusesHandler)
                    .with_methods(
                        &["onCommand", "onQuery", "onAudited"],
                        call_typed_buses_handler,
                    )
                    .into_value())
            });
        registry.add_class(metadata);
    });
    kernel(
        "TestTypedBusesKernel",
        &registry,
        php_array![
            "default_bus" => "command.bus",
            "buses" => php_array![
                "command.bus" => php_array!["messages" => DUMMY_COMMAND, "unwrap_exceptions" => true],
                "query.bus" => php_array!["messages" => php_array![DUMMY_MESSAGE_INTERFACE]],
            ],
        ],
        &[("test.command.bus", "command.bus"), ("test.query.bus", "query.bus")],
        |container| autoconfigured(container, TYPED_BUSES_HANDLER),
    )
    .boot()
}

#[test]
fn testABusDispatchesOnlyTheMessagesOfItsTypes() {
    let kernel = test_typed_buses_kernel();

    let envelope = dispatch_on(&kernel, "test.query.bus", dummy_message("Hey"), vec![]).unwrap();
    let handled: HandledStamp = envelope.last_of(HandledStamp::CLASS).unwrap();
    assert_eq!(&Value::from("Handled \"Hey\""), handled.get_result());

    let e = dispatch_on(&kernel, "test.command.bus", dummy_message("Hey"), vec![]).unwrap_err();
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException",
        e.class()
    );
    assert_eq!(
        format!(
            "This bus only dispatches messages of type \"{DUMMY_COMMAND}\", \"{DUMMY_MESSAGE}\" given."
        ),
        e.message().to_string_lossy()
    );
}

#[test]
fn testAllTheHandlersOfAMessageRunOnABusThatDispatchesIt() {
    let kernel = test_typed_buses_kernel();

    let message = fixture_message(
        AUDITED_DUMMY_MESSAGE,
        &[DUMMY_MESSAGE],
        &[DUMMY_MESSAGE_INTERFACE, AUDITED_MESSAGE],
        "Hey",
    );
    let envelope = dispatch_on(&kernel, "test.query.bus", message, vec![]).unwrap();

    assert_eq!(2, envelope.all_of(HandledStamp::CLASS).len());
}

#[test]
fn testABusCanThrowTheExceptionOfTheFailingHandler() {
    let kernel = test_typed_buses_kernel();

    let e = dispatch_on(&kernel, "test.command.bus", dummy_command(), vec![]).unwrap_err();

    assert_eq!("DomainException", e.class());
    assert_eq!("The command failed.", e.message().to_string_lossy());
}

#[test]
fn testTheServicesNeedingAnotherBundleAreDropped() {
    let kernel = test_messenger_kernel();
    let container = kernel.container().unwrap();

    // these need a lock factory, a cache pool, a stopwatch and a profiler, which only other bundles register
    for id in [
        "messenger.middleware.deduplicate_middleware",
        "messenger.listener.stop_worker_on_restart_signal_listener",
        "messenger.middleware.traceable",
        "data_collector.messenger",
    ] {
        assert!(!container.has(id), "{id}");
    }
}

/// `FailingDummyMessageHandler`, with its `$calls`.
fn register_failing_handler(registry: &mut ClassRegistry, calls: &Arc<AtomicUsize>) {
    let calls = Arc::clone(calls);
    let mut metadata = ClassMetadata::class(FAILING_HANDLER)
        .with_method(
            MethodMetadata::public("__invoke")
                .with_parameters(vec![ParameterMetadata::new("message", Some(DUMMY_MESSAGE))]),
        )
        .with_constructor(move |_| {
            let calls = Arc::clone(&calls);
            Ok(HandlerObject::value(
                FAILING_HANDLER,
                Arc::new(move |arguments: &[Value]| {
                    let text = message_text(arguments[0].as_object().unwrap());
                    let calls = calls.fetch_add(1, Ordering::SeqCst) + 1;
                    Err(thrown(
                        "RuntimeException",
                        format!("Handling \"{text}\" failed {calls} time(s)."),
                    ))
                }),
            ))
        });
    metadata
        .attributes
        .push(as_message_handler(PhpArray::new()));
    registry.add_class(metadata);
}

const SYNC_RETRY_ALIASES: &[(&str, &str)] = &[
    DEFAULT_BUS,
    (
        "test.messenger.transport.failed",
        "messenger.transport.failed",
    ),
];

/// `$envelope->last(SentToFailureTransportStamp::class)?->getOriginalReceiverName()`.
fn original_receiver_name(envelope: &Envelope) -> Option<String> {
    let stamp: SentToFailureTransportStamp =
        envelope.last_of(SentToFailureTransportStamp::CLASS)?;
    Some(stamp.get_original_receiver_name().to_owned())
}

#[test]
fn testTheSyncTransportRetriesThenSendsToTheFailureTransport() {
    let calls = Arc::new(AtomicUsize::new(0));
    let kernel = kernel(
        "TestSyncRetryKernel",
        &registry(|registry| register_failing_handler(registry, &calls)),
        php_array![
            "failure_transport" => "failed",
            "transports" => php_array![
                "sync_with_retry" => php_array![
                    "dsn" => "sync://?retry=true&failure_transport=true",
                    "retry_strategy" => php_array!["max_retries" => 2],
                ],
                "failed" => "in-memory://",
            ],
            "routing" => php_array![DUMMY_MESSAGE => "sync_with_retry"],
        ],
        SYNC_RETRY_ALIASES,
        |container| autoconfigured(container, FAILING_HANDLER),
    )
    .boot();

    let envelope = dispatch(&kernel, dummy_message("Hey"), vec![]);

    assert_eq!(3, calls.load(Ordering::SeqCst));
    assert_eq!(
        Some("sync_with_retry"),
        original_receiver_name(&envelope).as_deref()
    );

    let sent = sent(&kernel, "test.messenger.transport.failed");
    assert_eq!(1, sent.len());
    let failed = &sent[0];
    assert_eq!(DUMMY_MESSAGE, failed.get_message().class());
    assert_eq!(
        Some("sync_with_retry"),
        original_receiver_name(failed).as_deref()
    );
    let details: ErrorDetailsStamp = failed.last_of(ErrorDetailsStamp::CLASS).unwrap();
    assert_eq!(
        "Handling \"Hey\" failed 3 time(s).",
        details.get_exception_message().to_string_lossy()
    );
    assert_eq!(3, failed.all_of(RedeliveryStamp::CLASS).len());
}

const DEDUPLICATION_ALIASES: &[(&str, &str)] = &[
    ("test.lock.dedup.factory", "lock.dedup.factory"),
    DEFAULT_BUS,
    (
        "test.messenger.transport.async",
        "messenger.transport.async",
    ),
    ("test.event_dispatcher", "event_dispatcher"),
];

/// `TestDeduplicationKernel`.
fn test_deduplication_kernel(lock_factory: &str, with_default_lock_factory: bool) -> TestKernel {
    kernel(
        "TestDeduplicationKernel",
        &registry(|_| ()),
        php_array![
            "deduplication" => php_array!["lock_factory" => lock_factory],
            "transports" => php_array![
                "async" => php_array![
                    "dsn" => "in-memory://",
                    "retry_strategy" => php_array!["max_retries" => 0],
                ],
            ],
            "routing" => php_array![DUMMY_MESSAGE => "async"],
        ],
        DEDUPLICATION_ALIASES,
        move |container| {
            let factory = |id: &str| {
                let store = inline_service(Some(IN_MEMORY_STORE));
                let _ = container
                    .services()?
                    .set(Some(id), Some(LOCK_FACTORY))?
                    .args(php_array![store])?;
                Ok(())
            };
            factory("lock.dedup.factory")?;
            if with_default_lock_factory {
                factory("lock.factory")?;
            }
            Ok(())
        },
    )
}

#[rstest]
#[case::without_a_default_factory(false)]
#[case::with_a_default_factory(true)]
fn testDeduplicationUsesTheConfiguredLockFactory(#[case] with_default_lock_factory: bool) {
    let kernel = test_deduplication_kernel("lock.dedup.factory", with_default_lock_factory).boot();
    let transport = in_memory(&kernel, "test.messenger.transport.async");
    let deduplicate = || vec![stamp(DeduplicateStamp::new("message"))];

    let envelope = dispatch(&kernel, dummy_message("hello"), deduplicate());
    dispatch(&kernel, dummy_message("hello again"), deduplicate());

    assert_eq!(1, transport.get_sent().unwrap().len());

    let factory = lock_factory_of(&get(&kernel, "test.lock.dedup.factory")).unwrap();
    let lock = factory.create_lock("message", Some(300.0), true);
    assert!(!lock.acquire(false).unwrap());

    let mut event = WorkerMessageFailedEvent::new(
        envelope,
        "async",
        thrown("RuntimeException", "Handling failed."),
    );
    dispatcher_of(&get(&kernel, "test.event_dispatcher"))
        .unwrap()
        .dispatch(&mut event, None)
        .unwrap();

    assert!(lock.acquire(false).unwrap());
    lock.release().unwrap();
    dispatch(&kernel, dummy_message("hello after failure"), deduplicate());
    assert_eq!(2, transport.get_sent().unwrap().len());
}

#[test]
fn testAMissingDeduplicationLockFactoryIsReported() {
    let e = test_deduplication_kernel("lock.missing.factory", false)
        .try_boot()
        .map(drop)
        .expect_err("a ServiceNotFoundException");

    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
        e.class()
    );
    assert!(
        e.message().contains("The service \"messenger.middleware.deduplicate_middleware\" has a dependency on a non-existent service \"lock.missing.factory\"."),
        "{}",
        e.message()
    );
}

/// `FlowTenantStamp`.
#[derive(Debug, Clone)]
struct FlowTenantStamp {
    tenant: String,
}

impl PhpObject for FlowTenantStamp {
    fn class(&self) -> &str {
        FLOW_TENANT_STAMP
    }

    fn properties(&self) -> PhpArray {
        php_array!["tenant" => self.tenant.as_str()]
    }

    fn instance_of(&self, class: &str) -> bool {
        class == STAMP_INTERFACE || class == PROPAGATED_STAMP_INTERFACE
    }
}

impl StampInterface for FlowTenantStamp {}

fn flow_tenant_stamp(tenant: &str) -> Stamp {
    static REGISTER: LazyLock<()> = LazyLock::new(|| {
        ClassModel::new(FLOW_TENANT_STAMP)
            .implements(PROPAGATED_STAMP_INTERFACE)
            .promoted(Visibility::Public, "string", "tenant")
            .declare();
        classes::register_stamp(FLOW_TENANT_STAMP, |properties| {
            let tenant = properties.get(&"tenant".into()).unwrap();
            let tenant = tenant.to_php_string().unwrap();
            Ok(FlowTenantStamp {
                tenant: tenant.to_string_lossy().into_owned(),
            })
        });
    });
    LazyLock::force(&REGISTER);
    stamp(FlowTenantStamp {
        tenant: tenant.to_owned(),
    })
}

/// The tenants of the envelope.
fn tenants(envelope: &Envelope) -> Vec<String> {
    stamp_values(envelope, FLOW_TENANT_STAMP)
}

/// `FlowContextHandler`, with its `$handled`.
struct FlowContextHandler {
    bus: Arc<dyn MessageBusInterface>,
    handled: Arc<Mutex<Vec<Envelope>>>,
}

impl FlowContextHandler {
    fn call(&self, name: &str, arguments: &[Value]) -> Option<std::result::Result<Value, Thrown>> {
        let envelope = arguments[1].as_object().unwrap();
        let envelope = envelope.downcast_ref::<Envelope>().unwrap().clone();
        self.handled.lock().unwrap().push(envelope);
        let result = match name {
            "onDummyMessage" | "onThirdMessage" | "onFlowDelayedMessage" => {
                self.bus.dispatch(second_message(), vec![])
            }
            "onFlowDelayingMessage" => self.bus.dispatch(
                Arc::new(Plain(FLOW_DELAYED_MESSAGE)),
                vec![
                    stamp(DispatchAfterCurrentBusStamp {}),
                    flow_tenant_stamp("delayed"),
                ],
            ),
            "onSecondMessage" => return Some(Ok(Value::Null)),
            _ => return None,
        };
        Some(result.map(|_| Value::Null).map_err(|e| to_thrown(&e)))
    }
}

/// `TestFlowContextKernel`, and `FlowContextHandler::$handled`.
fn test_flow_context_kernel(
    registry: impl FnOnce(&mut dyn FnMut(&mut ClassRegistry)) -> Arc<ClassRegistry>,
) -> (Kernel, Arc<Mutex<Vec<Envelope>>>) {
    let handled = Arc::<Mutex<Vec<_>>>::default();
    let recorded = Arc::clone(&handled);
    let registry = registry(&mut |registry| {
        let recorded = Arc::clone(&recorded);
        let mut metadata = ClassMetadata::class(FLOW_CONTEXT_HANDLER)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("bus", Some(MESSAGE_BUS_INTERFACE)),
            ]))
            .with_constructor(move |arguments| {
                let service = FlowContextHandler {
                    bus: bus_of(&argument(arguments, 0, "bus")).unwrap(),
                    handled: Arc::clone(&recorded),
                };
                Ok(Service::new(FLOW_CONTEXT_HANDLER, service)
                    .with_methods(
                        &[
                            "onDummyMessage",
                            "onThirdMessage",
                            "onSecondMessage",
                            "onFlowDelayingMessage",
                            "onFlowDelayedMessage",
                        ],
                        FlowContextHandler::call,
                    )
                    .into_value())
            });
        for (name, class) in [
            ("onDummyMessage", DUMMY_MESSAGE),
            ("onThirdMessage", THIRD_MESSAGE),
            ("onSecondMessage", SECOND_MESSAGE),
            ("onFlowDelayingMessage", FLOW_DELAYING_MESSAGE),
            ("onFlowDelayedMessage", FLOW_DELAYED_MESSAGE),
        ] {
            let parameters = [("message", class), ("envelope", Envelope::CLASS)];
            metadata = metadata.with_method(handler_method(name, &parameters));
        }
        registry.add_class(metadata);
    });
    let kernel = kernel(
        "TestFlowContextKernel",
        &registry,
        php_array![
            "identity_stamps" => true,
            "transports" => php_array!["async" => "in-memory://", "sync" => "sync://"],
            "routing" => php_array![THIRD_MESSAGE => "sync"],
        ],
        &[DEFAULT_BUS],
        |container| autoconfigured(container, FLOW_CONTEXT_HANDLER),
    )
    .boot();
    (kernel, handled)
}

fn flow_context_kernel() -> (Kernel, Arc<Mutex<Vec<Envelope>>>) {
    test_flow_context_kernel(|register| registry(register))
}

#[track_caller]
fn handled<const N: usize>(handled: &Mutex<Vec<Envelope>>) -> [Envelope; N] {
    let handled = handled.lock().unwrap().clone();
    let count = handled.len();
    handled
        .try_into()
        .unwrap_or_else(|_| panic!("{count} messages were handled"))
}

const BUS_NAME: &str = "messenger.bus.default";

#[test]
fn testAReplayedDecodingFailureKeepsTheIdentityAndThePropagatedStampsOfItsMessage() {
    let (kernel, envelopes) = flow_context_kernel();

    let envelope = Envelope::new(
        dummy_message("Hey"),
        vec![
            stamp(BusNameStamp::new(BUS_NAME)),
            flow_tenant_stamp("t1"),
            stamp(MessageIdStamp::new("original-id")),
            stamp(CorrelationStamp::new("original-correlation")),
        ],
    );
    let encoded = PhpSerializer::new().encode(&envelope).unwrap();
    // what PhpSerializer::decode() returns for a body it cannot decode: the bus name only
    let failure = MessengerException::wrap_decoding_failure(encoded, "Could not decode Envelope.")
        .with([
            stamp(BusNameStamp::new(BUS_NAME)),
            stamp(ReceivedStamp::new("async")),
        ]);

    dispatch(&kernel, failure.into_object(), vec![]);

    let [decoded, child] = handled(&envelopes);
    assert_eq!(DUMMY_MESSAGE, decoded.get_message().class());
    assert_eq!(1, decoded.all_of(MessageIdStamp::CLASS).len());
    assert_eq!(Some("original-id"), message_id(&decoded).as_deref());
    assert_eq!(1, decoded.all_of(CorrelationStamp::CLASS).len());
    assert_eq!(
        Some("original-correlation"),
        correlation_id(&decoded).as_deref()
    );
    assert_eq!(SECOND_MESSAGE, child.get_message().class());
    assert_eq!(["t1"], *tenants(&child));
    assert_eq!(
        Some("original-correlation"),
        correlation_id(&child).as_deref()
    );
    assert_eq!(Some("original-id"), causation_id(&child).as_deref());
}

#[test]
fn testTheStampsOfAnUnverifiedDecodingFailureDoNotReachWhatItsSignedMessageDispatches() {
    let (kernel, envelopes) = flow_context_kernel();

    let bus_name = || stamp(BusNameStamp::new(BUS_NAME));
    let envelope = Envelope::new(
        dummy_message("Hey"),
        vec![bus_name(), flow_tenant_stamp("good")],
    );
    let encoded = PhpSerializer::new().encode(&envelope).unwrap();
    let unverified_stamps = vec![bus_name(), flow_tenant_stamp("evil")];
    let failure =
        MessengerException::wrap_decoding_failure(encoded, "Could not retrieve the claim.")
            .with(unverified_stamps.clone())
            .with([
                stamp(ReceivedStamp::new("async")),
                stamp(UnverifiedDecodingFailureStamp::new(
                    unverified_stamps,
                    vec![DUMMY_MESSAGE.to_owned()],
                )),
            ]);

    dispatch(&kernel, failure.into_object(), vec![]);

    let [decoded, child] = handled(&envelopes);
    assert_eq!(["good"], *tenants(&decoded));
    assert_eq!(["good"], *tenants(&child));
}

#[test]
fn testAMessageHandledThroughTheSyncTransportIsNotItsOwnCause() {
    let (kernel, envelopes) = flow_context_kernel();

    dispatch(&kernel, third_message(), vec![]);

    let [handled, child] = handled(&envelopes);
    assert_eq!(THIRD_MESSAGE, handled.get_message().class());
    assert!(handled.last(ReceivedStamp::CLASS).is_some());
    let id = message_id(&handled);
    assert!(id.is_some());
    assert_eq!(None, causation_id(&handled));
    assert_eq!(id, correlation_id(&handled));

    assert_eq!(SECOND_MESSAGE, child.get_message().class());
    assert_eq!(id, causation_id(&child));
    assert_eq!(id, correlation_id(&child));
}

/// `TestMessageIdGeneratorKernel::generateMessageId()`.
fn register_message_id_generator(registry: &mut ClassRegistry) {
    let method = MethodMetadata::public("generateMessageId")
        .with_static(true)
        .with_implementation(|_| Ok(Value::from("app-message-id")));
    registry.add_class(ClassMetadata::class(ID_GENERATOR_KERNEL).with_method(method));
}

/// The id of a message dispatched in a `TestMessageIdGeneratorKernel`.
fn generated_message_id(registry: &Arc<ClassRegistry>) -> Option<String> {
    let kernel = kernel(
        "TestMessageIdGeneratorKernel",
        registry,
        php_array![
            "identity_stamps" => true,
            "transports" => php_array!["async" => "in-memory://"],
            "routing" => php_array![DUMMY_MESSAGE => "async"],
        ],
        &[DEFAULT_BUS],
        |container| {
            let _ = container
                .services()?
                .set(Some("messenger.message_id_generator"), Some("Closure"))?
                .factory(php_array!["Closure", "fromCallable"])?
                .args(php_array![php_array![
                    ID_GENERATOR_KERNEL,
                    "generateMessageId"
                ]])?;
            Ok(())
        },
    )
    .boot();

    message_id(&dispatch(&kernel, dummy_message("Hey"), vec![]))
}

#[test]
fn testAnApplicationDefinedMessageIdGeneratorIsUsed() {
    let id = generated_message_id(&registry(register_message_id_generator));

    assert_eq!(Some("app-message-id"), id.as_deref());
}

#[test]
fn testAnApplicationDefinedMessageIdGeneratorIsUsedWithoutTheUidComponent() {
    let id = generated_message_id(&registry_without_uid(register_message_id_generator));

    assert_eq!(Some("app-message-id"), id.as_deref());
}

#[test]
fn testIdentityStampsGenerateTheirOwnIdsWithoutTheUidComponent() {
    let (kernel, _) = test_flow_context_kernel(|register| registry_without_uid(register));

    let id = message_id(&dispatch(&kernel, second_message(), vec![])).unwrap();

    assert_eq!(32, id.len());
    assert!(
        id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "{id}"
    );
}

#[test]
fn testAMessageHandledAfterTheCurrentBusIsTheContextOfWhatItsHandlerDispatches() {
    let (kernel, envelopes) = flow_context_kernel();

    let message = Arc::new(Plain(FLOW_DELAYING_MESSAGE));
    dispatch(&kernel, message, vec![flow_tenant_stamp("root")]);

    let [root, delayed, child] = handled(&envelopes);
    assert_eq!(FLOW_DELAYING_MESSAGE, root.get_message().class());
    assert_eq!(FLOW_DELAYED_MESSAGE, delayed.get_message().class());
    assert_eq!(SECOND_MESSAGE, child.get_message().class());

    let (root_id, delayed_id) = (message_id(&root), message_id(&delayed));
    assert!(root_id.is_some() && delayed_id.is_some());
    assert_eq!(root_id, causation_id(&delayed));
    assert_eq!(delayed_id, causation_id(&child));
    assert_eq!(root_id, correlation_id(&child));
    assert_eq!(["delayed"], *tenants(&delayed));
    assert_eq!(["delayed"], *tenants(&child));
}

/// The pass that removes the handler of `RedispatchMessage`, which asks
/// for a signature.
#[derive(Debug)]
struct RemoveRedispatchHandlerPass;

impl CompilerPassInterface for RemoveRedispatchHandlerPass {
    fn class(&self) -> &'static str {
        "RemoveRedispatchHandlerPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> ContainerResult<()> {
        container.remove_definition("messenger.redispatch_message_handler");
        Ok(())
    }
}

/// `$container->parameters()->set('kernel.secret', 's3cr3t')`.
fn set_secret(container: &ContainerConfigurator) -> ContainerResult<()> {
    container.parameters().set("kernel.secret", "s3cr3t")?;
    Ok(())
}

const SIGNING_ALIASES: &[(&str, &str)] = &[
    DEFAULT_BUS,
    (
        "test.messenger.transport.signed",
        "messenger.transport.signed",
    ),
    (
        "test.messenger.transport.plain",
        "messenger.transport.plain",
    ),
    SERIALIZER_LOCATOR,
];

#[test]
fn testOnlyTheTransportsThatSignEveryMessageSignWhenNoHandlerAsksForIt() {
    let kernel = kernel(
        "TestSigningKernel",
        &registry(|_| ()),
        php_array![
            "transports" => php_array![
                "signed" => php_array!["dsn" => "in-memory://?serialize=true", "sign" => true],
                "plain" => "in-memory://?serialize=true",
            ],
            "routing" => php_array![DUMMY_MESSAGE => php_array!["signed", "plain"]],
        ],
        SIGNING_ALIASES,
        set_secret,
    )
    .with_build(|container| {
        // the handler of RedispatchMessage asks for a signature: remove it so that no handler does
        let pass = Pass::new(RemoveRedispatchHandlerPass);
        container.add_compiler_pass(pass, PassType::BeforeOptimization, 100)?;
        Ok(())
    })
    .boot();

    dispatch(&kernel, dummy_message("hello"), vec![]);

    let signed = sent(&kernel, "test.messenger.transport.signed");
    assert_eq!(1, signed.len());
    assert_eq!(Some(&true), trust(&signed[0]).last());

    let plain = sent(&kernel, "test.messenger.transport.plain");
    assert_eq!(1, plain.len());
    assert_eq!(DUMMY_MESSAGE, plain[0].get_message().class());
    assert_eq!(0, trust(&plain[0]).len());
    assert_instance_of(
        PhpSerializer::CLASS,
        &located(&kernel, SERIALIZER_LOCATOR.0, "plain"),
    );
}

#[test]
fn testTheSyncTransportSendsASignedMessageToAFailureTransportThatSignsEveryMessage() {
    let calls = Arc::new(AtomicUsize::new(0));
    let kernel = kernel(
        "TestSignedSyncRetryKernel",
        &registry(|registry| register_failing_handler(registry, &calls)),
        php_array![
            "failure_transport" => "failed",
            "transports" => php_array![
                "sync_with_retry" => php_array![
                    "dsn" => "sync://?retry=true&failure_transport=true",
                    "retry_strategy" => php_array!["max_retries" => 1],
                    "sign" => true,
                ],
                "failed" => php_array!["dsn" => "in-memory://?serialize=true", "sign" => true],
            ],
            "routing" => php_array![DUMMY_MESSAGE => "sync_with_retry"],
        ],
        SYNC_RETRY_ALIASES,
        |container| {
            set_secret(container)?;
            autoconfigured(container, FAILING_HANDLER)
        },
    )
    .boot();

    dispatch(&kernel, dummy_message("Hey"), vec![]);

    assert_eq!(2, calls.load(Ordering::SeqCst));
    let failed = sent(&kernel, "test.messenger.transport.failed");
    assert_eq!(1, failed.len());
    assert_eq!(DUMMY_MESSAGE, failed[0].get_message().class());
    assert_eq!(Some(&true), trust(&failed[0]).last());
    assert_eq!(
        Some("sync_with_retry"),
        original_receiver_name(&failed[0]).as_deref()
    );
}

#[test]
fn testAFailureTransportThatSignsEveryMessageKeepsTheFailuresOfATransportThatDoesNotSignAsUnverified()
 {
    let kernel = kernel(
        "TestSignedFailureTransportKernel",
        &registry(|_| ()),
        php_array![
            "failure_transport" => "failed",
            "transports" => php_array![
                "plain" => "in-memory://?serialize=true",
                "failed" => php_array!["dsn" => "in-memory://?serialize=true", "sign" => true],
            ],
        ],
        &[DEFAULT_BUS, SERIALIZER_LOCATOR],
        set_secret,
    )
    .boot();
    let serializer = serializer_of(&located(&kernel, SERIALIZER_LOCATOR.0, "failed")).unwrap();
    let received = || vec![stamp(ReceivedStamp::new("plain"))];

    let encoded = serializer
        .encode(&Envelope::new(dummy_message("hello"), received()))
        .unwrap();
    let failed = serializer.decode(&encoded).unwrap();

    let headers = encoded.get(&"headers".into()).unwrap();
    assert_eq!(
        Some(&Value::from("unverified")),
        headers.as_array().unwrap().get(&"Sign-Trust".into())
    );
    assert_eq!(DUMMY_MESSAGE, failed.get_message().class());
    assert_eq!(Some(&false), trust(&failed).last());

    let redispatch = RedispatchMessage::new(
        dummy_message("hello"),
        TransportNames::Name("plain".to_owned()),
    );
    let encoded = serializer
        .encode(&Envelope::new(Arc::new(redispatch), received()))
        .unwrap();
    let failed = serializer.decode(&encoded).unwrap();
    assert_eq!(RedispatchMessage::CLASS, failed.get_message().class());
    assert_eq!(Some(&false), trust(&failed).last());

    let e = dispatch_on(
        &kernel,
        "test.messenger.default_bus",
        failed.into_object(),
        vec![],
    )
    .expect_err("The handler of a message signed as unverified must refuse it.");
    let wrapped = downcast::<HandlerFailedException>(&e)
        .unwrap()
        .get_wrapped_exceptions(None, false);
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\InvalidMessageSignatureException",
        wrapped[0].1.class()
    );
}

/// `TenantStampHeaderMapper`.
struct TenantStampHeaderMapper;

impl StampHeaderMapperInterface for TenantStampHeaderMapper {
    fn to_headers(&self, envelope: &Envelope) -> PhpArray {
        envelope
            .last_of::<FlowTenantStamp>(FLOW_TENANT_STAMP)
            .map_or_default(|stamp| php_array!["tenant" => stamp.tenant.as_str()])
    }

    fn to_stamps(&self, headers: &PhpArray) -> Vec<Stamp> {
        match headers.get(&"tenant".into()) {
            Some(Value::String(tenant)) => vec![flow_tenant_stamp(&tenant.to_string_lossy())],
            _ => vec![],
        }
    }
}

const SERIALIZER: &str = "Symfony\\Component\\Serializer\\Serializer";
const OBJECT_NORMALIZER: &str = "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer";
const JSON_ENCODER: &str = "Symfony\\Component\\Serializer\\Encoder\\JsonEncoder";

#[test]
fn testTheInteropSerializerMapsTheIdentityStampsAndTheStampsOfTheAutoconfiguredMappers() {
    let registry = registry(|registry| {
        add_class(
            registry,
            TENANT_MAPPER,
            &[STAMP_HEADER_MAPPER_INTERFACE],
            |_| {
                Ok(stamp_header_mapper_value(
                    TENANT_MAPPER,
                    Arc::new(TenantStampHeaderMapper),
                ))
            },
        );
    });
    let kernel = kernel(
        "TestInteropSerializerKernel",
        &registry,
        php_array![
            "transports" => php_array![
                "orders" => php_array![
                    "dsn" => "in-memory://",
                    "serializer" => "messenger.transport.interop_serializer",
                ],
            ],
        ],
        &[(
            "test.messenger.transport.interop_serializer",
            "messenger.transport.interop_serializer",
        )],
        |container| {
            let _ = container
                .services()?
                .set(Some("serializer"), Some(SERIALIZER))?
                .args(php_array![
                    php_array![inline_service(Some(OBJECT_NORMALIZER))],
                    php_array![inline_service(Some(JSON_ENCODER))],
                ])?;
            autoconfigured(container, TENANT_MAPPER)
        },
    )
    .boot();
    let serializer = get(&kernel, "test.messenger.transport.interop_serializer");
    let serializer = serializer_of(&serializer).unwrap();

    LazyLock::force(&crate::serializer_test::DUMMY);
    let encoded = serializer
        .encode(&Envelope::new(
            crate::serializer_test::dummy("Hey"),
            vec![
                stamp(MessageIdStamp::new("message-id")),
                flow_tenant_stamp("acme"),
            ],
        ))
        .unwrap();

    let headers = encoded.get(&"headers".into()).unwrap().as_array().unwrap();
    assert_eq!(
        Some(&Value::from("message-id")),
        headers.get(&"message_id".into())
    );
    assert_eq!(Some(&Value::from("acme")), headers.get(&"tenant".into()));

    let envelope = serializer.decode(&encoded).unwrap();

    assert_eq!(Some("message-id"), message_id(&envelope).as_deref());
    assert_eq!(["acme"], *tenants(&envelope));
}

#[test]
fn testAnOutboxCreatedFromADsnForwardsItsMessagesWhenConsumed() {
    let kernel = kernel(
        "TestOutboxDsnKernel",
        &registry(|_| ()),
        php_array![
            "transports" => php_array![
                "orders" => php_array![
                    "dsn" => "in-memory://",
                    "outbox" => "in-memory://?serialize=true",
                ],
            ],
            "routing" => php_array![DUMMY_MESSAGE => "orders"],
        ],
        &[
            DEFAULT_BUS,
            (
                "test.messenger.receiver_locator",
                "messenger.receiver_locator",
            ),
        ],
        no_services,
    )
    .boot();
    let receiver = |name: &str| {
        receiver_of(&located(&kernel, "test.messenger.receiver_locator", name)).unwrap()
    };
    let (orders, outbox) = (receiver("orders"), receiver("orders.outbox"));

    dispatch(&kernel, dummy_message("Hey"), vec![]);

    assert_eq!(0, orders.get(None).unwrap().len());
    assert_eq!(1, outbox.get(None).unwrap().len());

    let dispatcher = Arc::new(EventDispatcher::new());
    crate::harness::subscribe(
        &dispatcher,
        StopWorkerOnMessageLimitListener::new(1, None).unwrap(),
    );
    let bus = bus_of(&get(&kernel, "test.messenger.default_bus")).unwrap();
    run_worker("orders.outbox", Arc::clone(&outbox), bus, &dispatcher, None);

    assert_eq!(0, outbox.get(None).unwrap().len());
    let forwarded = orders.get(None).unwrap();
    assert_eq!(1, forwarded.len());
    assert_eq!(DUMMY_MESSAGE, forwarded[0].get_message().class());
    assert_eq!("Hey", message_text(forwarded[0].get_message()));
}

/// `CloseableTransport`.
#[derive(Default)]
struct CloseableTransport {
    connected: AtomicBool,
    close_count: AtomicUsize,
}

impl ReceiverInterface for CloseableTransport {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        Ok(Vec::new())
    }

    fn ack(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn reject(&self, _envelope: &Envelope) -> Result<()> {
        Ok(())
    }

    fn as_closeable(&self) -> Option<&dyn CloseableTransportInterface> {
        Some(self)
    }
}

impl SenderInterface for CloseableTransport {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        self.connected.store(true, Ordering::SeqCst);
        Ok(envelope)
    }

    fn class(&self) -> String {
        "Symfony\\Component\\Messenger\\Tests\\CloseableTransport".to_owned()
    }
}

impl CloseableTransportInterface for CloseableTransport {
    fn close(&self) -> Result<()> {
        self.connected.store(false, Ordering::SeqCst);
        self.close_count.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

impl TransportInterface for CloseableTransport {}

/// `CloseableTransportFactory`.
struct CloseableTransportFactory;

impl TransportFactoryInterface for CloseableTransportFactory {
    fn create_transport(
        &self,
        _dsn: &str,
        _options: &PhpArray,
        _serializer: Arc<dyn SerializerInterface>,
    ) -> Result<Transport> {
        Ok(Arc::new(CloseableTransport::default()))
    }

    fn supports(&self, dsn: &str, _options: &PhpArray) -> bool {
        dsn.starts_with("closeable://")
    }
}

#[test]
fn testTheTransportsAreClosedWhenTheKernelShutsDown() {
    let registry = registry(|registry| {
        add_class(
            registry,
            CLOSEABLE_FACTORY,
            &[TRANSPORT_FACTORY_INTERFACE],
            |_| {
                Ok(TransportFactoryObject::value(
                    CLOSEABLE_FACTORY,
                    Arc::new(CloseableTransportFactory),
                ))
            },
        );
    });
    let kernel = kernel(
        "TestCloseableTransportKernel",
        &registry,
        php_array![
            "transports" => php_array!["async" => "closeable://", "memory" => "in-memory://"],
            "routing" => php_array![DUMMY_MESSAGE => "async"],
        ],
        &[
            DEFAULT_BUS,
            (
                "test.messenger.transport.async",
                "messenger.transport.async",
            ),
            (
                "test.messenger.transport.memory",
                "messenger.transport.memory",
            ),
        ],
        |container| {
            let _ = container
                .services()?
                .set(Some(CLOSEABLE_FACTORY), None)?
                .tag("messenger.transport_factory", PhpArray::new())?;
            Ok(())
        },
    )
    .boot();
    let transport = transport_of(&get(&kernel, "test.messenger.transport.async")).unwrap();
    let transport: Arc<CloseableTransport> = (transport as Arc<dyn Any + Send + Sync>)
        .downcast()
        .unwrap();
    in_memory(&kernel, "test.messenger.transport.memory");

    dispatch(&kernel, dummy_message("Hey"), vec![]);
    assert!(transport.connected.load(Ordering::SeqCst));

    get(&kernel, "services_resetter")
        .as_object()
        .unwrap()
        .call_method("reset", &[])
        .unwrap()
        .unwrap();
    assert!(transport.connected.load(Ordering::SeqCst));

    kernel.shutdown().unwrap();

    assert!(!transport.connected.load(Ordering::SeqCst));
    assert_eq!(1, transport.close_count.load(Ordering::SeqCst));
}

/// The pass that reads the handled messages of the bus.
#[derive(Debug)]
struct ReadHandlersPass(Arc<Mutex<Vec<String>>>);

impl CompilerPassInterface for ReadHandlersPass {
    fn class(&self) -> &'static str {
        "ReadHandlersPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> ContainerResult<()> {
        let locator = container.get_definition("command.bus.messenger.handlers_locator")?;
        let handlers = locator.argument(0)?;
        let handlers = handlers.as_array().unwrap();
        self.0.lock().unwrap().extend(
            handlers
                .keys()
                .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned()),
        );
        Ok(())
    }
}

#[test]
fn testHandlersLocatorIsAvailableInDefaultPriorityCompilerPass() {
    let handled_messages = Arc::<Mutex<Vec<String>>>::default();
    let registry = registry(|registry| {
        let mut method = handler_method("__invoke", &[("command", DUMMY_COMMAND)]);
        method.attributes = vec![as_message_handler(php_array!["bus" => "command.bus"])];
        registry.add_class(ClassMetadata::class(LOCATOR_TEST_HANDLER).with_method(method));
    });
    let read = Arc::clone(&handled_messages);
    kernel(
        "TestHandlersLocatorCompilerPassKernel",
        &registry,
        php_array![
            "default_bus" => "command.bus",
            "buses" => php_array!["command.bus" => PhpArray::new()],
        ],
        &[],
        |container| autoconfigured(container, LOCATOR_TEST_HANDLER),
    )
    .with_build(move |container| {
        let pass = Pass::new(ReadHandlersPass(Arc::clone(&read)));
        container.add_compiler_pass(pass, PassType::BeforeOptimization, 0)?;
        Ok(())
    })
    .boot();

    let handled_messages = handled_messages.lock().unwrap();
    assert!(
        handled_messages.contains(&DUMMY_COMMAND.to_owned()),
        "{handled_messages:?}"
    );
}

#[rstest]
#[case::without_debug(false)]
#[case::with_debug(true)]
fn testTheBusIsTracedWhenTheProfilerIsEnabled(#[case] debug: bool) {
    let kernel = kernel(
        "TestTracedMessengerKernel",
        &registry(|_| ()),
        php_array![
            "transports" => php_array!["async" => "in-memory://"],
            "routing" => php_array![DUMMY_MESSAGE => "async"],
        ],
        &[DEFAULT_BUS],
        |container| {
            let _ = container
                .services()?
                .set(Some("profiler"), Some("stdClass"))?;
            Ok(())
        },
    );
    let kernel = if debug {
        kernel.boot()
    } else {
        kernel.without_debug().boot()
    };
    let bus = traceable_bus_of(&get(&kernel, "test.messenger.default_bus"))
        .expect("a TraceableMessageBus");

    dispatch(&kernel, dummy_message("hello"), vec![]);

    assert_eq!(1, bus.get_dispatched_messages().len());
}
