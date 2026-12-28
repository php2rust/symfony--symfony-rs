//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\SchedulerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Scheduler`
//! test case (`functional_app`). The fixtures of
//! `Tests/Fixtures/Messenger` are Rust objects of their classes, which
//! PHP's recording declares with their attributes:
//! [`register_services`] gives the container their constructors. PHP's
//! runs are recorded too (`data/functional/Scheduler.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SchedulerTest.php
#![allow(non_snake_case)]

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::args::Parameter;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_framework_bundle::test::WebTestCase;
use serde_json::Value as Json;
use symfony_clock::object::ClockObject;
use symfony_clock::{MockClock, SharedClock};
use symfony_console::application::SharedCommand;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::input::Input;
use symfony_console::input::{SuggestedValues, input_argument};
use symfony_console::output::output::OutputInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_lock::key::Key as LockKey;
use symfony_lock::lock::Lock;
use symfony_lock::store::in_memory_store::InMemoryStore;
use symfony_messenger::dependency_injection::services::{TransportObject, bus_of};
use symfony_messenger::stamp::ReceivedStamp;
use symfony_messenger::transport::Transport;
use symfony_scheduler::dependency_injection::services::ScheduleProviderObject;
use symfony_scheduler::generator::StateCache;
use symfony_scheduler::messenger::SchedulerTransport;
use symfony_scheduler::{RecurringMessage, Schedule, ScheduleProviderInterface};

use super::functional_app::{AbstractWebTestCase, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SchedulerTest";

/// The namespace of `Tests/Fixtures/Messenger`.
const FIXTURES: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\";

fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
}

/// What PHP recorded for the test `test`.
fn recorded(test: &str) -> &'static Json {
    &data("Scheduler").expect("recorded")["kernels"]["config.yml"]["scheduler_runs"][test]
}

/// A fixture object without state (`FooMessage`, `BarMessage`,
/// `DummyTaskWithCustomReceiver`, `StatefulTask`).
#[derive(Debug)]
struct Plain(String);

impl PhpObject for Plain {
    fn class(&self) -> &str {
        &self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke")
            .then_some(Ok(Value::Null))
    }
}

fn plain(name: &str) -> Object {
    Arc::new(Plain(fixture(name)))
}

/// `DummySchedule::$recurringMessages`.
static RECURRING_MESSAGES: Mutex<Vec<RecurringMessage>> = Mutex::new(Vec::new());

/// `DummySchedule`: `getSchedule()` gives a schedule of
/// `$recurringMessages`, stateful over an `ArrayAdapter` and locked by
/// an in-memory lock.
struct DummySchedule;

impl ScheduleProviderInterface for DummySchedule {
    fn get_schedule(&self) -> Arc<Schedule> {
        let schedule = Schedule::new(None);
        let messages = RECURRING_MESSAGES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        schedule.add(messages).expect("add");
        schedule.stateful(StateCache::Pool(Arc::new(
            symfony_cache::ArrayAdapter::new(),
        )));
        schedule.lock(Arc::new(Lock::new(
            LockKey::new("dummy"),
            Arc::new(InMemoryStore::new()),
            None,
            true,
        )));
        schedule
    }
}

/// The calls a fixture recorded (`DummyTask::$calls`): per method, in
/// the order of the first call, the arguments of each call.
type Calls = Vec<(String, Vec<Value>)>;

static DUMMY_TASK_CALLS: Mutex<Calls> = Mutex::new(Vec::new());

fn record(calls: &Mutex<Calls>, method: &str, arguments: Value) {
    let mut calls = calls.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, list)) = calls.iter_mut().find(|(m, _)| m == method) {
        list.push(arguments);
    } else {
        calls.push((method.to_owned(), vec![arguments]));
    }
}

/// `DummyTask`: `attributesOnMethod(string $a, int $b)` and
/// `__call($name, $arguments)` record their calls.
#[derive(Debug)]
struct DummyTask;

impl PhpObject for DummyTask {
    fn class(&self) -> &str {
        static CLASS: LazyLock<String> = LazyLock::new(|| fixture("DummyTask"));
        &CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["attributesOnMethod".to_owned(), "__call".to_owned()]
    }

    fn method_parameters(&self, name: &str) -> Option<Vec<Parameter>> {
        name.eq_ignore_ascii_case("attributesOnMethod")
            .then(|| vec![Parameter::required("a"), Parameter::required("b")])
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("__call") {
            let method = arguments
                .first()
                .and_then(Value::as_string)
                .map_or_else(String::new, |m| m.to_string_lossy().into_owned());
            record(
                &DUMMY_TASK_CALLS,
                &method,
                arguments.get(1).cloned().unwrap_or_default(),
            );
        } else {
            // `attributesOnMethod()`, or another method through `__call()`
            let method = if name.eq_ignore_ascii_case("attributesOnMethod") {
                "attributesOnMethod"
            } else {
                name
            };
            record(
                &DUMMY_TASK_CALLS,
                method,
                Value::Array(PhpArray::list(arguments.iter().cloned())),
            );
        }
        Some(Ok(Value::Null))
    }
}

static DUMMY_COMMAND_CALLS: Mutex<Calls> = Mutex::new(Vec::new());

/// `DummyCommand`: `#[AsCommand(name: 'test:dummy-command')]`, an
/// optional `dummy-argument`; `execute()` records the argument.
struct DummyCommand;

impl CommandHandler for DummyCommand {
    fn class(&self) -> &str {
        static CLASS: LazyLock<String> = LazyLock::new(|| fixture("DummyCommand"));
        &CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::new("test:dummy-command"))
    }

    fn configure(&mut self, command: &mut Command) -> symfony_console::exception::Result<()> {
        command.add_argument(
            "dummy-argument",
            Some(input_argument::OPTIONAL),
            "",
            Value::Null,
            SuggestedValues::None,
        )?;
        Ok(())
    }

    fn overrides_execute(&self) -> bool {
        true
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> symfony_console::exception::Result<i64> {
        let argument = input.get_argument("dummy-argument")?;
        let mut calls = DUMMY_COMMAND_CALLS
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some((_, list)) = calls.iter_mut().find(|(m, _)| m == "execute") {
            list.push(argument);
        } else {
            calls.push(("execute".to_owned(), vec![argument]));
        }
        Ok(SUCCESS)
    }
}

/// Declares the constructors of the fixtures.
pub fn register_services(registry: &mut ClassRegistry) {
    let mut add =
        |name: &str, constructor: fn(&PhpArray) -> symfony_dependency_injection::Result<Value>| {
            let class = fixture(name);
            let metadata = registry
                .class(&class)
                .map_or_else(|| ClassMetadata::class(&class), |c| (*c).clone())
                .with_constructor(constructor);
            registry.add_implementation(metadata);
        };
    add("DummySchedule", |_| {
        Ok(ScheduleProviderObject::value(
            fixture("DummySchedule"),
            Arc::new(DummySchedule),
        ))
    });
    add("DummyTask", |_| Ok(Value::new_object(DummyTask)));
    add("DummyCommand", |_| {
        let command = Command::with_handler(DummyCommand, None)
            .map_err(|e| symfony_dependency_injection::Error::logic(e.to_string()))?;
        Ok(SharedCommand::new(command).to_value())
    });
    add("StatefulTask", |_| Ok(Value::Object(plain("StatefulTask"))));
    add("DummyTaskWithCustomReceiver", |_| {
        Ok(Value::Object(plain("DummyTaskWithCustomReceiver")))
    });
}

/// Boots the kernel and sets the `clock` service to a `MockClock` at
/// `now`.
fn boot(case: &WebTestCase<AbstractWebTestCase>, now: &str) -> Arc<MockClock> {
    case.boot_kernel(&php_array!["test_case" => "Scheduler"])
        .expect("bootKernel");
    let clock = Arc::new(MockClock::new(now, None).expect("MockClock"));
    case.with_test_container(|container| {
        container.set(
            "clock",
            ClockObject::value(
                "Symfony\\Component\\Clock\\MockClock",
                Arc::clone(&clock) as SharedClock,
            ),
        )
    })
    .expect("set clock");
    clock
}

fn service(case: &WebTestCase<AbstractWebTestCase>, id: &str) -> Value {
    case.with_test_container(|container| container.get(id, InvalidBehavior::Exception))
        .expect(id)
        .expect(id)
}

/// `$container->get('receivers')`: whether it has `name`, and its
/// transport.
fn receiver(case: &WebTestCase<AbstractWebTestCase>, name: &str) -> (bool, Transport) {
    let receivers = service(case, "receivers");
    let locator = symfony_dependency_injection::object::downcast::<
        symfony_dependency_injection::service_locator::ServiceLocator,
    >(&receivers)
    .expect("a service locator");
    let has = locator.has(name);
    let transport = transport_service(&locator.get(name).expect(name));
    (has, transport)
}

/// The transport of a transport service.
fn transport_service(value: &Value) -> Transport {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<TransportObject>())
        .expect("a transport service")
        .transport()
        .expect("a transport")
}

fn is_scheduler_transport(transport: &Transport) -> bool {
    symfony_messenger::transport::transport_is::<SchedulerTransport>(transport)
}

/// `$getCalls($sleep)` of `testAutoconfiguredScheduler()`: the calls of
/// the messages the transport gives after the clock sleeps.
fn dispatch_all(
    case: &WebTestCase<AbstractWebTestCase>,
    clock: &MockClock,
    transport: &Transport,
    receiver: &str,
    sleep: i64,
) {
    clock.sleep(sleep).expect("sleep");
    let bus = bus_of(&service(
        case,
        "Symfony\\Component\\Messenger\\MessageBusInterface",
    ))
    .expect("a bus");
    for envelope in transport.get(None).expect("get") {
        let envelope = envelope.with_stamp(ReceivedStamp::new(receiver));
        bus.dispatch(envelope.into_object(), Vec::new())
            .expect("dispatch");
    }
}

/// The calls as PHP's JSON gives them (`[]` for none).
fn calls_json(calls: &Calls) -> Json {
    if calls.is_empty() {
        return Json::Array(Vec::new());
    }
    Json::Object(
        calls
            .iter()
            .map(|(method, list)| {
                (
                    method.clone(),
                    Json::Array(list.iter().map(to_json).collect()),
                )
            })
            .collect(),
    )
}

fn to_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Int(n) => Json::from(*n),
        Value::String(s) => Json::from(s.to_string_lossy().into_owned()),
        Value::Array(array) if array.is_list() => {
            Json::Array(array.values().map(to_json).collect())
        }
        Value::Array(array) => Json::Object(
            array
                .iter()
                .map(|(k, v)| {
                    let key = match k {
                        php2rs_compatibility_tools::value::Key::Int(n) => n.to_string(),
                        php2rs_compatibility_tools::value::Key::Str(s) => {
                            s.to_string_lossy().into_owned()
                        }
                    };
                    (key, to_json(v))
                })
                .collect(),
        ),
        other => Json::from(other.debug_type()),
    }
}

#[test]
fn testScheduler() {
    with_test_case(CLASS, "testScheduler", |case| {
        let foo = plain("FooMessage");
        let bar = plain("BarMessage");
        let at = |date: &str| {
            Some(
                symfony_scheduler::trigger::periodical_trigger::DateInput::Date(
                    php2rs_compatibility_tools::date::DateTimeImmutable::new(date, None)
                        .expect("a date"),
                ),
            )
        };
        let scheduled_messages = vec![
            RecurringMessage::every(
                "5 minutes",
                Arc::clone(&foo),
                at("2020-01-01T00:00:00Z"),
                None,
            )
            .expect("every"),
            RecurringMessage::every(
                "5 minutes",
                Arc::clone(&bar),
                at("2020-01-01T00:01:00Z"),
                None,
            )
            .expect("every"),
        ];
        *RECURRING_MESSAGES
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = scheduled_messages;

        let clock = boot(case, "2020-01-01T00:09:59Z");
        let (has, cron) = receiver(case, "scheduler_dummy");
        assert!(has);
        assert!(is_scheduler_transport(&cron));
        assert_eq!(recorded("scheduler")["has"], Json::Bool(has));

        let name = |message: &Object| {
            if Arc::ptr_eq(message, &foo) {
                "foo"
            } else if Arc::ptr_eq(message, &bar) {
                "bar"
            } else {
                "other"
            }
        };
        let fetch = |sleep: f64| -> Vec<&'static str> {
            if 0.0 < sleep {
                clock.sleep(sleep).expect("sleep");
            }
            cron.get(None)
                .expect("get")
                .iter()
                .map(|envelope| name(envelope.get_message()))
                .collect()
        };

        let fetches = [
            fetch(0.0),
            fetch(1.0),
            fetch(1.0),
            fetch(60.0),
            fetch(600.0),
        ];
        assert_eq!(Vec::<&str>::new(), fetches[0]);
        assert_eq!(vec!["foo"], fetches[1]);
        assert_eq!(Vec::<&str>::new(), fetches[2]);
        assert_eq!(vec!["bar"], fetches[3]);
        assert_eq!(vec!["foo", "bar", "foo", "bar"], fetches[4]);
        let php: Vec<Vec<&str>> = recorded("scheduler")["fetches"]
            .as_array()
            .expect("fetches")
            .iter()
            .map(|fetch| {
                fetch
                    .as_array()
                    .expect("a fetch")
                    .iter()
                    .map(|pair| pair[1].as_str().expect("a name"))
                    .collect()
            })
            .collect();
        assert_eq!(php, fetches);
    });
}

#[test]
fn testAutoconfiguredScheduler() {
    with_test_case(CLASS, "testAutoconfiguredScheduler", |case| {
        let clock = boot(case, "2023-10-26T08:59:59Z");
        let (has, cron) = receiver(case, "scheduler_dummy_task");
        assert!(has);
        assert!(is_scheduler_transport(&cron));

        let get_calls = |sleep: i64| -> Calls {
            DUMMY_TASK_CALLS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
            dispatch_all(case, &clock, &cron, "scheduler_dummy_task", sleep);
            DUMMY_TASK_CALLS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        };
        let runs = [
            get_calls(0),
            get_calls(1),
            get_calls(5),
            get_calls(5),
            get_calls(3595),
        ];

        let list = |values: Vec<Value>| Value::Array(PhpArray::list(values));
        let s = Value::from;
        assert_eq!(Calls::new(), runs[0]);
        assert_eq!(
            vec![
                ("__invoke".to_owned(), vec![list(vec![Value::Int(1)])]),
                ("method2".to_owned(), vec![list(vec![s("2")])]),
                (
                    "attributesOnMethod".to_owned(),
                    vec![list(vec![s("5"), Value::Int(6)])]
                ),
            ],
            runs[1]
        );
        assert_eq!(
            vec![("__invoke".to_owned(), vec![list(vec![Value::Int(3)])])],
            runs[2]
        );
        assert_eq!(
            vec![("__invoke".to_owned(), vec![list(vec![Value::Int(3)])])],
            runs[3]
        );
        let calls = &runs[4];
        let get = |method: &str| {
            calls
                .iter()
                .find(|(m, _)| m == method)
                .map_or_else(Vec::new, |(_, list)| list.clone())
        };
        assert_eq!(779, get("__invoke").len());
        assert_eq!(vec![list(vec![s("2")])], get("method2"));
        assert_eq!(vec![list(vec![s("4")])], get("method4"));
        assert_eq!(
            vec![
                list(vec![s("9")]),
                list(vec![s("9b")]),
                Value::Array(php_array!["named" => "9"]),
            ],
            get("method5")
        );
        assert_eq!(
            vec![
                list(vec![s("5"), Value::Int(6)]),
                list(vec![s("7"), Value::Int(8)]),
            ],
            get("attributesOnMethod")
        );

        let php = recorded("dummy_task");
        assert_eq!(php["has"], Json::Bool(has));
        let php_calls = php["calls"].as_array().expect("calls");
        for (i, run) in runs.iter().enumerate() {
            assert_eq!(php_calls[i], calls_json(run), "run {i}");
        }
    });
}

#[test]
fn testAutoconfiguredSchedulerCommand() {
    with_test_case(CLASS, "testAutoconfiguredSchedulerCommand", |case| {
        let clock = boot(case, "2023-10-26T08:59:59Z");
        let (has, cron) = receiver(case, "scheduler_dummy_command");
        assert!(has);
        assert!(is_scheduler_transport(&cron));

        let get_calls = |sleep: i64| -> Calls {
            DUMMY_COMMAND_CALLS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
            dispatch_all(case, &clock, &cron, "scheduler_dummy_command", sleep);
            DUMMY_COMMAND_CALLS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        };
        let runs = [get_calls(0), get_calls(1)];

        assert_eq!(Calls::new(), runs[0]);
        assert_eq!(
            vec![("execute".to_owned(), vec![Value::Null, Value::from("test")])],
            runs[1]
        );

        let php = recorded("dummy_command");
        assert_eq!(php["has"], Json::Bool(has));
        let php_calls = php["calls"].as_array().expect("calls");
        for (i, run) in runs.iter().enumerate() {
            assert_eq!(php_calls[i], calls_json(run), "run {i}");
        }
    });
}

#[test]
fn testSchedulerWithCustomTransport() {
    with_test_case(CLASS, "testSchedulerWithCustomTransport", |case| {
        boot(case, "2023-10-26T08:59:59Z");
        let (has, transport) = receiver(case, "scheduler_custom_receiver");
        assert!(has);
        let custom = transport_service(&service(case, "scheduler_custom_receiver"));
        let same = Arc::ptr_eq(&custom, &transport);
        assert!(same);
        let php = recorded("custom_receiver");
        assert_eq!(php["has"], Json::Bool(has));
        assert_eq!(php["same"], Json::Bool(same));
    });
}

/// `runStatefulSchedule()`.
fn run_stateful_schedule(case: &WebTestCase<AbstractWebTestCase>) -> usize {
    let clock = boot(case, "2023-10-26T08:59:59Z");
    let (_, cron) = receiver(case, "scheduler_stateful");

    assert_eq!(0, cron.get(None).expect("get").len());
    clock.sleep(1).expect("sleep");

    cron.get(None).expect("get").len()
}

#[test]
fn testStatefulScheduleStateIsResetWhenTheKernelIsShutDown() {
    with_test_case(CLASS, "testStatefulScheduleState", |case| {
        assert_eq!(1, run_stateful_schedule(case));

        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        assert_eq!(1, run_stateful_schedule(case));
    });
}
