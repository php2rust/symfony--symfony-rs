//! The run-time constructors of the scheduler classes a container builds
//! (feature `dependency-injection`): `AddScheduleMessengerPass` (for
//! `FrameworkBundle::build()`), the services of `FrameworkBundle`'s
//! `scheduler.php` (`SchedulerTransportFactory`,
//! `ServiceCallMessageHandler`, `DispatchSchedulerEventListener`,
//! `DebugCommand`) and what `AddScheduleMessengerPass`
//! defines for each schedule (`Schedule` with its method calls,
//! `RecurringMessage::every()` and `cron()`, `ServiceCallMessage`).
//!
//! A schedule service is a [`ScheduleObject`], a schedule provider a
//! [`ScheduleProviderObject`], a recurring message a
//! [`RecurringMessageObject`].
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_cache::dependency_injection::pool_of;
use symfony_clock::PsrClockInterface;
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::bundle_support::service::add_interfaces;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{Error as DiError, ErrorKind, Result as DiResult};
use symfony_event_dispatcher::Subscription;
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, declare_subscriber, dispatcher_of,
};
use symfony_lock::dependency_injection::{LOCK_INTERFACE, lock_of};
use symfony_messenger::container::ContainerInterface;
use symfony_messenger::dependency_injection::services::{
    HandlerObject, TransportFactoryObject, declare_handler, receiver_of,
};
use symfony_messenger::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerMessageReceivedEvent,
};
use symfony_messenger::transport::receiver::ReceiverInterface;

use super::AddScheduleMessengerPass;
use crate::attribute::{AsCronTask, AsPeriodicTask, AsSchedule};
use crate::command::{DebugCommand, Schedules};
use crate::event_listener::{DispatchSchedulerEventListener, Receivers};
use crate::generator::StateCache;
use crate::messenger::{SchedulerTransportFactory, ServiceCallMessage, ServiceCallMessageHandler};
use crate::recurring_message::RecurringMessage;
use crate::schedule::Schedule;
use crate::schedule_provider_interface::ScheduleProviderInterface;
use crate::trigger::cron_expression_trigger::TimeZone;
use crate::trigger::periodical_trigger::{DateInput, Frequency};

/// `ScheduleProviderInterface::class`.
pub const SCHEDULE_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\Scheduler\\ScheduleProviderInterface";

/// A schedule provider service: `getSchedule()`.
pub struct ScheduleProviderObject {
    class: String,
    provider: Arc<dyn ScheduleProviderInterface>,
}

impl fmt::Debug for ScheduleProviderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ScheduleProviderObject")
            .field(&self.class)
            .finish()
    }
}

impl ScheduleProviderObject {
    /// The provider `provider` of the class `class`, as a PHP value.
    pub fn value(class: impl Into<String>, provider: Arc<dyn ScheduleProviderInterface>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            provider,
        })
    }
}

impl PhpObject for ScheduleProviderObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        SCHEDULE_PROVIDER_INTERFACE.eq_ignore_ascii_case(class)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getSchedule".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getSchedule")
            .then(|| Ok(ScheduleObject::value(self.provider.get_schedule())))
    }
}

/// A `Schedule` service: `add(...$messages)`, `stateful($state)`,
/// `lock($lock)`, `processOnlyLastMissedRun($onlyLastMissed)` and
/// `getSchedule()`.
pub struct ScheduleObject(Arc<Schedule>);

impl fmt::Debug for ScheduleObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ScheduleObject").field(&self.0).finish()
    }
}

impl ScheduleObject {
    /// The schedule `schedule` as a PHP value.
    pub fn value(schedule: Arc<Schedule>) -> Value {
        Value::new_object(Self(schedule))
    }

    /// The `TypeError` of a method argument of another type.
    fn refused(method: &str, position: usize, name: &str, expected: &str, given: &Value) -> Thrown {
        Thrown::new(
            "TypeError",
            format!(
                "{}::{method}(): Argument #{position} (${name}) must be of type {expected}, {} given",
                Schedule::CLASS,
                given.debug_type()
            ),
            0,
        )
    }

    /// `stateful($state)`.
    fn stateful(&self, arguments: &[Value]) -> Result<(), Thrown> {
        let state = arguments.first().cloned().unwrap_or_default();
        let pool = pool_of(&state).ok_or_else(|| {
            Self::refused(
                "stateful",
                1,
                "state",
                "Symfony\\Contracts\\Cache\\CacheInterface",
                &state,
            )
        })?;
        self.0.stateful(StateCache::Pool(pool));
        Ok(())
    }

    /// `lock($lock)`.
    fn lock(&self, arguments: &[Value]) -> Result<(), Thrown> {
        let lock = arguments.first().cloned().unwrap_or_default();
        let lock = lock_of(&lock)
            .ok_or_else(|| Self::refused("lock", 1, "lock", LOCK_INTERFACE, &lock))?;
        self.0.lock(lock);
        Ok(())
    }

    fn add(&self, arguments: &[Value]) -> Result<Value, Thrown> {
        let mut messages = Vec::new();
        for (position, argument) in arguments.iter().enumerate() {
            let Some(message) = recurring_message_of(argument) else {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::add(): Argument #{} must be of type {}, {} given",
                        Schedule::CLASS,
                        position + 1,
                        RecurringMessage::CLASS,
                        argument.debug_type()
                    ),
                    0,
                ));
            };
            messages.push(message);
        }
        self.0
            .add(messages)
            .map_err(|error| Thrown::new(error.class_name(), error.message(), 0))?;
        Ok(Self::value(Arc::clone(&self.0)))
    }
}

impl PhpObject for ScheduleObject {
    fn class(&self) -> &str {
        Schedule::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        SCHEDULE_PROVIDER_INTERFACE.eq_ignore_ascii_case(class)
    }

    fn methods(&self) -> Vec<String> {
        [
            "add",
            "stateful",
            "lock",
            "processOnlyLastMissedRun",
            "getSchedule",
        ]
        .map(str::to_owned)
        .into()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let this = |()| Self::value(Arc::clone(&self.0));
        Some(match name.to_ascii_lowercase().as_str() {
            "add" => self.add(arguments),
            "stateful" => self.stateful(arguments).map(this),
            "lock" => self.lock(arguments).map(this),
            "processonlylastmissedrun" => {
                self.0
                    .process_only_last_missed_run(arguments.first().is_some_and(Value::is_truthy));
                Ok(this(()))
            }
            "getschedule" => Ok(this(())),
            _ => return None,
        })
    }
}

/// The schedule provider a PHP value holds: a [`ScheduleProviderObject`]
/// or a [`ScheduleObject`].
pub fn provider_of(value: &Value) -> Option<Arc<dyn ScheduleProviderInterface>> {
    let object = value.as_object()?;
    if let Some(provider) = object.downcast_ref::<ScheduleProviderObject>() {
        return Some(Arc::clone(&provider.provider));
    }
    let schedule = object.downcast_ref::<ScheduleObject>()?;
    Some(Arc::clone(&schedule.0) as Arc<dyn ScheduleProviderInterface>)
}

/// A `RecurringMessage` service: `withJitter($maxSeconds)`.
#[derive(Debug)]
pub struct RecurringMessageObject(RecurringMessage);

impl RecurringMessageObject {
    /// The recurring message `message` as a PHP value.
    pub fn value(message: RecurringMessage) -> Value {
        Value::new_object(Self(message))
    }
}

impl PhpObject for RecurringMessageObject {
    fn class(&self) -> &str {
        RecurringMessage::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["withJitter".to_owned(), "getId".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("withJitter") {
            let max_seconds = match arguments.first() {
                None => 60,
                Some(Value::Int(seconds)) => *seconds,
                Some(other) => {
                    return Some(Err(Thrown::new(
                        "TypeError",
                        format!(
                            "{}::withJitter(): Argument #1 ($maxSeconds) must be of type int, {} given",
                            RecurringMessage::CLASS,
                            other.debug_type()
                        ),
                        0,
                    )));
                }
            };
            Some(Ok(Self::value(self.0.with_jitter(max_seconds))))
        } else if name.eq_ignore_ascii_case("getId") {
            Some(Ok(Value::from(self.0.get_id())))
        } else {
            None
        }
    }
}

/// The recurring message a PHP value holds, if it is one.
pub fn recurring_message_of(value: &Value) -> Option<RecurringMessage> {
    let object = value
        .as_object()?
        .downcast_ref::<RecurringMessageObject>()?;
    Some(object.0.clone())
}

/// The argument at `position`, or named `name` (with or without `$`).
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .or_else(|| arguments.get(&Key::from(format!("${name}").as_str())))
        .filter(|value| !matches!(value, Value::Null))
        .cloned()
}

fn type_error(method: &str, position: i64, name: &str, expected: &str, given: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
    )
}

fn thrown_error(thrown: &Thrown) -> DiError {
    DiError::new(
        ErrorKind::Other(thrown.class.clone()),
        thrown.message.to_string_lossy().into_owned(),
    )
}

fn scheduler_error(error: &crate::Error) -> DiError {
    DiError::new(
        ErrorKind::Other(error.class_name().to_owned()),
        error.message(),
    )
}

/// The `$message` argument of `RecurringMessage::every()` and `cron()`.
fn message(method: &str, arguments: &PhpArray, position: i64) -> DiResult<Object> {
    match argument(arguments, position, "message") {
        Some(Value::Object(object)) => Ok(object),
        other => Err(type_error(
            method,
            position + 1,
            "message",
            "object",
            &other.unwrap_or_default(),
        )),
    }
}

/// A `string|\DateTimeImmutable` date argument.
fn date(
    method: &str,
    arguments: &PhpArray,
    position: i64,
    name: &str,
) -> DiResult<Option<DateInput>> {
    match argument(arguments, position, name) {
        None => Ok(None),
        Some(Value::String(text)) => {
            Ok(Some(DateInput::String(text.to_string_lossy().into_owned())))
        }
        Some(value) => php2rs_compatibility_tools::date::object::date_of(&value).map_or_else(
            || {
                Err(type_error(
                    method,
                    position + 1,
                    name,
                    "DateTimeImmutable|string",
                    &value,
                ))
            },
            |date| Ok(Some(DateInput::Date(date))),
        ),
    }
}

/// `RecurringMessage::every($frequency, $message, $from, $until)`.
fn every(arguments: &PhpArray) -> DiResult<Value> {
    const METHOD: &str = "Symfony\\Component\\Scheduler\\RecurringMessage::every";
    let frequency = match argument(arguments, 0, "frequency") {
        Some(Value::Int(n)) => Frequency::Int(n),
        Some(Value::Float(x)) => Frequency::Float(x),
        Some(Value::String(text)) => Frequency::String(text.to_string_lossy().into_owned()),
        other => {
            return Err(type_error(
                METHOD,
                1,
                "frequency",
                "DateInterval|string|int",
                &other.unwrap_or_default(),
            ));
        }
    };
    let message = message(METHOD, arguments, 1)?;
    let from = date(METHOD, arguments, 2, "from")?;
    let until = date(METHOD, arguments, 3, "until")?;
    RecurringMessage::every(frequency, message, from, until)
        .map(RecurringMessageObject::value)
        .map_err(|error| scheduler_error(&error))
}

/// `RecurringMessage::cron($expression, $message, $timezone)`.
fn cron(arguments: &PhpArray) -> DiResult<Value> {
    const METHOD: &str = "Symfony\\Component\\Scheduler\\RecurringMessage::cron";
    let expression = match argument(arguments, 0, "expression") {
        Some(Value::String(text)) => text.to_string_lossy().into_owned(),
        other => {
            return Err(type_error(
                METHOD,
                1,
                "expression",
                "string",
                &other.unwrap_or_default(),
            ));
        }
    };
    let message = message(METHOD, arguments, 1)?;
    let timezone = match argument(arguments, 2, "timezone") {
        None => None,
        Some(Value::String(name)) => Some(TimeZone::Name(name.to_string_lossy().into_owned())),
        Some(value) => Some(TimeZone::Zone(
            php2rs_compatibility_tools::date::object::zone_of(&value).ok_or_else(|| {
                type_error(METHOD, 3, "timezone", "DateTimeZone|string|null", &value)
            })?,
        )),
    };
    RecurringMessage::cron(&expression, message, timezone)
        .map(RecurringMessageObject::value)
        .map_err(|error| scheduler_error(&error))
}

/// `new ServiceCallMessage($serviceId, $method, $arguments)`.
fn new_service_call_message(arguments: &PhpArray) -> DiResult<Value> {
    const METHOD: &str =
        "Symfony\\Component\\Scheduler\\Messenger\\ServiceCallMessage::__construct";
    let service_id = match argument(arguments, 0, "serviceId") {
        Some(Value::String(id)) => id.to_string_lossy().into_owned(),
        other => {
            return Err(type_error(
                METHOD,
                1,
                "serviceId",
                "string",
                &other.unwrap_or_default(),
            ));
        }
    };
    let method = match argument(arguments, 1, "method") {
        None => None,
        Some(Value::String(method)) => Some(method.to_string_lossy().into_owned()),
        Some(other) => return Err(type_error(METHOD, 2, "method", "string", &other)),
    };
    let call_arguments = match argument(arguments, 2, "arguments") {
        None => PhpArray::new(),
        Some(Value::Array(array)) => array,
        Some(other) => return Err(type_error(METHOD, 3, "arguments", "array", &other)),
    };
    Ok(Value::Object(
        ServiceCallMessage::new(service_id, method.as_deref(), call_arguments).into_object(),
    ))
}

/// The service locator a PHP value holds.
fn locator_of(value: Option<Value>) -> Option<Value> {
    value.filter(|value| {
        symfony_dependency_injection::object::downcast::<ServiceLocator>(value).is_some()
    })
}

/// The schedule providers of a service locator argument.
struct LocatorProviders(Value);

impl ContainerInterface<dyn ScheduleProviderInterface> for LocatorProviders {
    fn has(&self, id: &str) -> bool {
        symfony_dependency_injection::object::downcast::<ServiceLocator>(&self.0)
            .is_some_and(|locator| locator.has(id))
    }

    fn get(&self, id: &str) -> Option<Arc<dyn ScheduleProviderInterface>> {
        let locator = symfony_dependency_injection::object::downcast::<ServiceLocator>(&self.0)?;
        provider_of(&locator.get(id).ok()?)
    }
}

/// `new SchedulerTransportFactory($scheduleProviders, $clock,
/// $useMessengerRouting)`.
fn new_scheduler_transport_factory(arguments: &PhpArray) -> DiResult<Value> {
    let Some(locator) = locator_of(argument(arguments, 0, "scheduleProviders")) else {
        return Err(type_error(
            "Symfony\\Component\\Scheduler\\Messenger\\SchedulerTransportFactory::__construct",
            1,
            "scheduleProviders",
            "Psr\\Container\\ContainerInterface",
            &argument(arguments, 0, "scheduleProviders").unwrap_or_default(),
        ));
    };
    let clock = argument(arguments, 1, "clock")
        .as_ref()
        .and_then(symfony_clock::object::clock_of);
    // `?bool $useMessengerRouting = false`: null is not the default
    let given = ["useMessengerRouting", "$useMessengerRouting"]
        .into_iter()
        .map(Key::from)
        .chain([Key::Int(2)])
        .find_map(|key| arguments.get(&key));
    let use_messenger_routing = match given {
        None => Some(false),
        Some(Value::Null) => None,
        Some(value) => Some(value.is_truthy()),
    };
    Ok(TransportFactoryObject::value(
        SchedulerTransportFactory::CLASS,
        Arc::new(SchedulerTransportFactory::new(
            Arc::new(LocatorProviders(locator)),
            clock,
            use_messenger_routing,
        )),
    ))
}

/// The receivers of a service locator argument.
struct LocatorReceivers(Value);

impl ContainerInterface<dyn ReceiverInterface> for LocatorReceivers {
    fn has(&self, id: &str) -> bool {
        symfony_dependency_injection::object::downcast::<ServiceLocator>(&self.0)
            .is_some_and(|locator| locator.has(id))
    }

    fn get(&self, id: &str) -> Option<Arc<dyn ReceiverInterface>> {
        let locator = symfony_dependency_injection::object::downcast::<ServiceLocator>(&self.0)?;
        receiver_of(&locator.get(id).ok()?)
    }
}

/// `new DispatchSchedulerEventListener($scheduleProviderLocator,
/// $eventDispatcher, $receiverLocator)`.
fn new_event_listener(arguments: &PhpArray) -> DiResult<Value> {
    const METHOD: &str =
        "Symfony\\Component\\Scheduler\\EventListener\\DispatchSchedulerEventListener::__construct";
    let Some(providers) = locator_of(argument(arguments, 0, "scheduleProviderLocator")) else {
        return Err(type_error(
            METHOD,
            1,
            "scheduleProviderLocator",
            "Psr\\Container\\ContainerInterface",
            &argument(arguments, 0, "scheduleProviderLocator").unwrap_or_default(),
        ));
    };
    let dispatcher = argument(arguments, 1, "eventDispatcher").unwrap_or_default();
    let dispatcher = dispatcher_of(&dispatcher).ok_or_else(|| {
        type_error(
            METHOD,
            2,
            "eventDispatcher",
            "Psr\\EventDispatcher\\EventDispatcherInterface",
            &dispatcher,
        )
    })?;
    let receivers = locator_of(argument(arguments, 2, "receiverLocator"))
        .map(|locator| Arc::new(LocatorReceivers(locator)) as Receivers);
    let listener = DispatchSchedulerEventListener::new(
        Arc::new(LocatorProviders(providers)),
        dispatcher,
        receivers,
    );
    Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
}

/// `new DebugCommand($schedules, $clock)`.
fn new_debug_command(arguments: &PhpArray) -> DiResult<Value> {
    let locator = argument(arguments, 0, "schedules").unwrap_or_default();
    let Some(services) = symfony_dependency_injection::object::downcast::<ServiceLocator>(&locator)
    else {
        return Err(type_error(
            "Symfony\\Component\\Scheduler\\Command\\DebugCommand::__construct",
            1,
            "schedules",
            "Symfony\\Contracts\\Service\\ServiceProviderInterface",
            &locator,
        ));
    };
    let mut schedules = Schedules::new();
    for (name, _) in services.get_provided_services() {
        let provider = services.get(&name)?;
        let provider = provider_of(&provider).ok_or_else(|| {
            DiError::runtime(format!(
                "The schedule \"{name}\" must be of type {SCHEDULE_PROVIDER_INTERFACE}, {} given.",
                provider.debug_type()
            ))
        })?;
        schedules.push((name, provider));
    }
    let clock = argument(arguments, 1, "clock")
        .as_ref()
        .and_then(symfony_clock::object::clock_of)
        .map(|clock| clock as Arc<dyn PsrClockInterface>);
    let command = DebugCommand::command(schedules, clock).map_err(|error| {
        DiError::new(ErrorKind::Other(error.class().to_owned()), error.message())
    })?;
    Ok(SharedCommand::new(command).to_value())
}

/// `new ServiceCallMessageHandler($serviceLocator)`.
fn new_service_call_message_handler(arguments: &PhpArray) -> DiResult<Value> {
    let Some(locator) = locator_of(argument(arguments, 0, "serviceLocator")) else {
        return Err(type_error(
            "Symfony\\Component\\Scheduler\\Messenger\\ServiceCallMessageHandler::__construct",
            1,
            "serviceLocator",
            "Psr\\Container\\ContainerInterface",
            &argument(arguments, 0, "serviceLocator").unwrap_or_default(),
        ));
    };
    let services: crate::messenger::Services = Arc::new(move |id: &str| {
        let Some(locator) =
            symfony_dependency_injection::object::downcast::<ServiceLocator>(&locator)
        else {
            return Err(Thrown::new("Error", "The service locator is gone.", 0));
        };
        match locator.get(id) {
            Ok(Value::Object(service)) => Ok(service),
            Ok(other) => Err(Thrown::new(
                "Error",
                format!("Call to a member function on {}", other.debug_type()),
                0,
            )),
            Err(error) => Err(Thrown::new(error.class(), error.message(), error.code())),
        }
    });
    let handler = ServiceCallMessageHandler::new(services);
    Ok(HandlerObject::value(
        ServiceCallMessageHandler::CLASS,
        Arc::new(move |arguments: &[Value]| {
            let message = arguments
                .first()
                .and_then(Value::as_object)
                .and_then(|object| object.downcast_ref::<ServiceCallMessage>().cloned());
            let Some(message) = message else {
                return Err(Arc::new(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::__invoke(): Argument #1 ($message) must be of type {}, {} given",
                        ServiceCallMessageHandler::CLASS,
                        ServiceCallMessage::CLASS,
                        arguments
                            .first()
                            .map_or_else(|| "null".to_owned(), Value::debug_type)
                    ),
                    0,
                ))
                    as symfony_messenger::exception::Throwable);
            };
            handler
                .invoke(&message)
                .map_err(|thrown| Arc::new(thrown) as symfony_messenger::exception::Throwable)
        }),
    ))
}

/// `metadata` with the static method `name` implemented by
/// `implementation`: the recorded method if there is one, else a public
/// one returning `return_type`.
fn with_static_method(
    mut metadata: ClassMetadata,
    name: &str,
    return_type: &str,
    implementation: fn(&PhpArray) -> DiResult<Value>,
) -> ClassMetadata {
    let method = MethodMetadata::public(name)
        .with_static(true)
        .with_return_type(return_type)
        .with_implementation(implementation);
    match metadata
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case(name))
    {
        Some(recorded) => recorded.implementation = method.implementation,
        None => metadata.methods.push(method),
    }
    metadata
}

/// What `registry` knows of `class`, or a new class.
fn known(registry: &ClassRegistry, class: &str) -> ClassMetadata {
    registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
}

/// Adds `class` to `registry` with `constructor`, keeping what the
/// registry knows of it.
fn add(registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> DiResult<Value>) {
    let metadata = known(registry, class).with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the Clock component, which this component
/// requires: `ServicesBundle` then has the `clock` service.
fn register_clock(registry: &mut ClassRegistry) {
    const CLOCK: &str = "Symfony\\Component\\Clock\\Clock";
    const INTERFACES: [&str; 2] = [
        "Symfony\\Component\\Clock\\ClockInterface",
        "Psr\\Clock\\ClockInterface",
    ];
    add_interfaces(registry, &INTERFACES);
    if known(registry, CLOCK).constructor.is_none() {
        add(registry, CLOCK, |_| {
            Ok(symfony_clock::object::ClockObject::value(
                CLOCK,
                Arc::new(symfony_clock::Clock::default()),
            ))
        });
    }
}

/// Declares to `registry` the constructors of `AddScheduleMessengerPass`,
/// the attributes, `SchedulerTransportFactory`, `ServiceCallMessageHandler`,
/// `ServiceCallMessage` and `Schedule`, and `RecurringMessage::every()`
/// and `cron()`.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_clock(registry);
    #[cfg(feature = "serializer")]
    register_normalizer(registry);
    add(registry, AddScheduleMessengerPass::CLASS, |_| {
        Ok(Pass::new(AddScheduleMessengerPass::new()).to_value())
    });
    add(
        registry,
        SchedulerTransportFactory::CLASS,
        new_scheduler_transport_factory,
    );
    add(
        registry,
        DispatchSchedulerEventListener::CLASS,
        new_event_listener,
    );
    declare_subscriber(
        registry,
        DispatchSchedulerEventListener::CLASS,
        [
            (WorkerMessageReceivedEvent::CLASS, "onMessageReceived"),
            (WorkerMessageHandledEvent::CLASS, "onMessageHandled"),
            (WorkerMessageFailedEvent::CLASS, "onMessageFailed"),
        ]
        .map(|(event, method)| (event, Subscription::Method(method))),
    );
    add(registry, DebugCommand::CLASS, new_debug_command);
    add(
        registry,
        ServiceCallMessageHandler::CLASS,
        new_service_call_message_handler,
    );
    declare_handler(
        registry,
        ServiceCallMessageHandler::CLASS,
        ServiceCallMessage::CLASS,
    );
    add(
        registry,
        ServiceCallMessage::CLASS,
        new_service_call_message,
    );
    add(registry, AsSchedule::CLASS, |a| {
        AsSchedule::new(a)
            .map(Value::new_object)
            .map_err(|t| thrown_error(&t))
    });
    add(registry, AsCronTask::CLASS, |a| {
        AsCronTask::new(a)
            .map(Value::new_object)
            .map_err(|t| thrown_error(&t))
    });
    add(registry, AsPeriodicTask::CLASS, |a| {
        AsPeriodicTask::new(a)
            .map(Value::new_object)
            .map_err(|t| thrown_error(&t))
    });
    add(registry, Schedule::CLASS, |_| {
        Ok(ScheduleObject::value(Schedule::new(None)))
    });
    #[cfg(feature = "serializer")]
    add(
        registry,
        crate::messenger::SchedulerTriggerNormalizer::CLASS,
        |_| {
            Ok(
                symfony_serializer::component_object::ComponentObject::value(Arc::new(
                    crate::messenger::SchedulerTriggerNormalizer::new(),
                )),
            )
        },
    );
    let recurring = known(registry, RecurringMessage::CLASS);
    let recurring = with_static_method(recurring, "every", "self", every);
    let mut recurring = with_static_method(recurring, "cron", "self", cron);
    // AddScheduleMessengerPass names the arguments
    for method in &mut recurring.methods {
        let parameters = match method.name.as_str() {
            "every" => vec![
                ParameterMetadata::new("frequency", None),
                ParameterMetadata::new("message", Some("object")),
                ParameterMetadata::new("from", None).with_default(Value::Null),
                ParameterMetadata::new("until", None).with_default("3000-01-01".into()),
            ],
            "cron" => vec![
                ParameterMetadata::new("expression", Some("string")),
                ParameterMetadata::new("message", Some("object")),
                ParameterMetadata::new("timezone", None).with_default(Value::Null),
            ],
            _ => continue,
        };
        *method = method.clone().with_parameters(parameters);
    }
    registry.add_class(recurring);
}

/// The normalizer that `SchedulerBundle` gives to the `serializer` service.
#[cfg(feature = "serializer")]
fn register_normalizer(registry: &mut ClassRegistry) {
    add(
        registry,
        crate::messenger::SchedulerTriggerNormalizer::CLASS,
        |_| {
            Ok(
                symfony_serializer::component_object::ComponentObject::value(Arc::new(
                    crate::messenger::SchedulerTriggerNormalizer,
                )),
            )
        },
    );
}
