//! `Tests/Fixtures/App`: the application that a parallel worker boots.
//!
//! Upstream: none

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::exception::{DelayedMessageHandlingException, Result, thrown};
use php2rs_rustfony_messenger::execution::{WorkerFactory, WorkerServices};
use php2rs_rustfony_messenger::handler::{BatchHandler, HandlerDescriptor, HandlersLocator, Job};
use php2rs_rustfony_messenger::middleware::{
    HandleMessageMiddleware, MiddlewareInterface, StackInterface,
};
use php2rs_rustfony_messenger::routable_message_bus::RoutableMessageBus;
use php2rs_rustfony_messenger::stamp::{
    FlushBatchHandlersStamp, NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, Stamp, StampInterface,
    TrustStamp,
};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface};
use symfony_dependency_injection::ErrorKind;
use symfony_dependency_injection::services_resetter::ServicesResetterInterface;

use crate::harness::message_text;
use crate::support::{
    CHILD_DUMMY_MESSAGE, DUMMY_MESSAGE, DummyStamp, SECOND_MESSAGE, THIRD_MESSAGE,
};

/// `UnionTypeTwoMessage`: its dispatch ends with the failure of a delayed
/// message.
pub const UNION_TYPE_TWO_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\UnionTypeTwoMessage";
const CONNECT_STAMP: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\App\\ConnectStamp";
const FAILING_RESET_STAMP: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\App\\FailingResetStamp";

/// `ConnectStamp`: makes the worker add a [`ConnectionStamp`].
pub fn connect_stamp() -> Stamp {
    Arc::new(DummyStamp {
        class: CONNECT_STAMP,
        parents: &[],
    })
}

/// `FailingResetStamp`: makes the reset of services fail in the worker that
/// handles the message.
pub fn failing_reset_stamp() -> Stamp {
    Arc::new(DummyStamp {
        class: FAILING_RESET_STAMP,
        parents: &[],
    })
}

macro_rules! app_stamp {
    ($name:ident, $class:literal, $($non_sendable:ident)?) => {
        impl $name {
            pub const CLASS: &'static str =
                concat!("Symfony\\Component\\Messenger\\Tests\\Fixtures\\App\\", $class);
        }

        impl PhpObject for $name {
            fn class(&self) -> &str {
                Self::CLASS
            }

            fn properties(&self) -> PhpArray {
                PhpArray::new()
            }

            fn instance_of(&self, class: &str) -> bool {
                class == STAMP_INTERFACE $(|| class == $non_sendable)?
            }
        }

        impl StampInterface for $name {}
    };
}

/// `ConnectionStamp`: a stamp that is not sent.
#[derive(Debug, Clone)]
pub struct ConnectionStamp;

app_stamp!(
    ConnectionStamp,
    "ConnectionStamp",
    NON_SENDABLE_STAMP_INTERFACE
);

/// `HandledByBusStamp`.
#[derive(Debug, Clone)]
pub struct HandledByBusStamp(pub &'static str);

app_stamp!(HandledByBusStamp, "HandledByBusStamp",);

/// `SeenByWorkerStamp`.
#[derive(Debug, Clone)]
pub struct SeenByWorkerStamp {
    pub stamp_classes: Vec<String>,
    pub trusted: Option<bool>,
}

app_stamp!(SeenByWorkerStamp, "SeenByWorkerStamp",);

/// What a test sees of the applications: `BatchHandlingMiddleware::$log`
/// and `ResettableService::$resets`.
#[derive(Clone, Default)]
pub struct App {
    log: Arc<Mutex<Vec<String>>>,
    resets: Arc<AtomicUsize>,
}

impl App {
    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub fn resets(&self) -> usize {
        self.resets.load(Ordering::SeqCst)
    }

    /// `Fixtures/App/bin/console`.
    pub fn factory(&self) -> WorkerFactory {
        let app = self.clone();
        Arc::new(move || Ok(app.boot()))
    }

    /// `new App()`.
    fn boot(&self) -> WorkerServices {
        let failing = Arc::new(AtomicBool::new(false));
        let bus = |name| -> Arc<dyn MessageBusInterface> {
            Arc::new(MessageBus::new(vec![
                Arc::new(StampingMiddleware {
                    bus_name: name,
                    failing: Arc::clone(&failing),
                }),
                Arc::new(BatchHandlingMiddleware::new(&self.log)),
            ]))
        };
        let default_bus = bus("default.bus");
        let mut buses = ServiceMap::<dyn MessageBusInterface>::default();
        buses.set("message.bus", Arc::clone(&default_bus));
        buses.set("other.bus", bus("other.bus"));

        WorkerServices {
            bus: Arc::new(RoutableMessageBus::new(Arc::new(buses), Some(default_bus))),
            services_resetter: Some(Arc::new(ResettableService {
                resets: Arc::clone(&self.resets),
                failing,
            })),
        }
    }
}

/// `ResettableService`, with the resetter that calls it.
struct ResettableService {
    resets: Arc<AtomicUsize>,
    failing: Arc<AtomicBool>,
}

impl ServicesResetterInterface for ResettableService {
    fn reset(&self) -> symfony_dependency_injection::Result<()> {
        self.resets.fetch_add(1, Ordering::SeqCst);
        if self.failing.load(Ordering::SeqCst) {
            return Err(symfony_dependency_injection::Error::new(
                ErrorKind::Other("RuntimeException".to_owned()),
                "Reset failed.",
            ));
        }
        Ok(())
    }

    fn shutdown(&self) -> symfony_dependency_injection::Result<()> {
        Ok(())
    }
}

struct StampingMiddleware {
    bus_name: &'static str,
    failing: Arc<AtomicBool>,
}

impl MiddlewareInterface for StampingMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let mut stamps: Vec<Stamp> = vec![
            Arc::new(HandledByBusStamp(self.bus_name)),
            Arc::new(SeenByWorkerStamp {
                stamp_classes: envelope
                    .all()
                    .iter()
                    .map(|(class, _)| class.clone())
                    .collect(),
                trusted: envelope
                    .last_of::<TrustStamp>(TrustStamp::CLASS)
                    .map(|stamp| stamp.is_trusted()),
            }),
        ];
        if envelope.last(CONNECT_STAMP).is_some() {
            stamps.push(Arc::new(ConnectionStamp));
        }
        if envelope.last(FAILING_RESET_STAMP).is_some() {
            self.failing.store(true, Ordering::SeqCst);
        }

        stack.next().handle(envelope.with(stamps), stack)
    }
}

/// A handler with the alias `succeeds`.
fn succeeds(result: &'static str) -> HandlerDescriptor {
    HandlerDescriptor::closure(
        move |_| Ok(Value::from(result)),
        php_array!["alias" => "succeeds"],
    )
}

struct BatchHandlingMiddleware {
    log: Arc<Mutex<Vec<String>>>,
    middleware: HandleMessageMiddleware,
}

impl BatchHandlingMiddleware {
    fn new(log: &Arc<Mutex<Vec<String>>>) -> Self {
        let handler = |options| batch_size_reporting_handler(log).descriptor(options);
        let mut second = PhpArray::new();
        second.insert("alias", Value::from("second"));
        let handlers = vec![
            (DUMMY_MESSAGE, vec![handler(PhpArray::new())]),
            (CHILD_DUMMY_MESSAGE, vec![handler(second)]),
            (
                SECOND_MESSAGE,
                vec![
                    succeeds("second"),
                    HandlerDescriptor::closure(
                        |_| Err(thrown("RuntimeException", "Expected handler failure.")),
                        PhpArray::new(),
                    ),
                ],
            ),
            (UNION_TYPE_TWO_MESSAGE, vec![succeeds("two")]),
            (
                THIRD_MESSAGE,
                vec![HandlerDescriptor::closure(
                    |_| Ok(Value::from("third")),
                    PhpArray::new(),
                )],
            ),
        ];
        Self {
            log: Arc::clone(log),
            middleware: HandleMessageMiddleware::new(
                Arc::new(HandlersLocator::new(
                    handlers
                        .into_iter()
                        .map(|(class, descriptors)| (class.to_owned(), descriptors))
                        .collect(),
                )),
                false,
                None,
            ),
        }
    }
}

impl MiddlewareInterface for BatchHandlingMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let message = envelope.get_message();
        let name = if envelope.last(FlushBatchHandlersStamp::CLASS).is_some() {
            "flush".to_owned()
        } else if [DUMMY_MESSAGE, CHILD_DUMMY_MESSAGE].contains(&message.class()) {
            message_text(message)
        } else {
            message.class().to_owned()
        };
        self.log.lock().unwrap().push(format!("begin {name}"));
        let result = self.middleware.handle(envelope, stack);
        self.log.lock().unwrap().push(format!("end {name}"));

        match result {
            Ok(envelope) if name == UNION_TYPE_TWO_MESSAGE => {
                Err(DelayedMessageHandlingException::from_list(
                    vec![thrown("RuntimeException", "Expected delayed failure.")],
                    Some(envelope),
                )
                .into_throwable())
            }
            result => result,
        }
    }
}

/// `BatchSizeReportingHandler`: acks each job with the size of its batch.
fn batch_size_reporting_handler(log: &Arc<Mutex<Vec<String>>>) -> Arc<BatchHandler> {
    let log = Arc::clone(log);
    Arc::new(
        BatchHandler::new(
            "Symfony\\Component\\Messenger\\Tests\\Fixtures\\App\\BatchSizeReportingHandler",
            Box::new(move |jobs: &[Job]| {
                let texts: Vec<_> = jobs
                    .iter()
                    .map(|(message, _)| message_text(message))
                    .collect();
                log.lock()
                    .unwrap()
                    .push(format!("process {}", texts.join(",")));
                if texts.iter().any(|text| text == "fail") {
                    return Err(thrown("RuntimeException", "Parallel handler failed."));
                }
                let batch_size = Value::Int(i64::try_from(jobs.len()).unwrap());
                for (_, ack) in jobs {
                    ack.ack(batch_size.clone())?;
                }
                Ok(())
            }),
        )
        .with_batch_size(2),
    )
}
