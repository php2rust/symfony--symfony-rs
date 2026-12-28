//! The controllers of `FrameworkBundle`'s functional `TestBundle` that need
//! no more than a service or two, with the services and the messages they
//! use: `ConfigureContainerController` and `Greeter`,
//! `MessengerController` with the messages and handlers of
//! `Tests/Fixtures/Messenger`, `RateLimiterController`,
//! `TestStateController` and `TestStateService`, and
//! `WebhookSenderController`. Each has a container constructor and the
//! program its actions are.
//!
//! PHP's static properties are per thread here: the kernel handles the
//! requests in the test's thread, and tests run side by side.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/ConfigureContainer/Greeter.php Tests/Functional/Bundle/TestBundle/Controller/ConfigureContainerController.php Tests/Functional/Bundle/TestBundle/Controller/MessengerController.php Tests/Functional/Bundle/TestBundle/Controller/RateLimiterController.php Tests/Functional/Bundle/TestBundle/Controller/TestStateController.php Tests/Functional/Bundle/TestBundle/Controller/WebhookSenderController.php Tests/Functional/Bundle/TestBundle/TestServiceContainer/TestStateService.php Tests/Fixtures/Messenger/BarMessage.php Tests/Fixtures/Messenger/ChainedMessage.php Tests/Fixtures/Messenger/ChainedMessageHandler.php Tests/Fixtures/Messenger/FooMessage.php Tests/Fixtures/Messenger/RecordingMessageHandler.php

use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{
    Handle, Key, Object, PhpArray, PhpObject, Thrown, Value, php_array,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_expression_language::expression::Expression;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_http_kernel::rate_limit_attribute_listener::RateLimit;
use symfony_messenger::dependency_injection::services::bus_of;
use symfony_messenger::exception::ThrowableError;
use symfony_messenger::stamp::{DelayStamp, Stamp};
use symfony_remote_event::RemoteEvent;
use symfony_webhook::bundle::services::transport_of;
use symfony_webhook::messenger::SendWebhookMessage;
use symfony_webhook::subscriber::Subscriber;

/// The namespace of the test bundle.
const TEST_BUNDLE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\";

/// The namespace of the messages and their handlers.
const MESSENGER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\";

/// `Greeter::class`.
pub const GREETER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\ConfigureContainer\\Greeter";

/// `FooMessage::class`.
pub const FOO_MESSAGE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\FooMessage";

/// `BarMessage::class`.
pub const BAR_MESSAGE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\BarMessage";

/// `ChainedMessage::class`.
pub const CHAINED_MESSAGE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\ChainedMessage";

/// The body of an action, with the controller and its arguments.
pub type Body = fn(&Value, &[Value]) -> Result<ControllerResult, Throwable>;

fn controller_class(name: &str) -> String {
    format!("{TEST_BUNDLE}Controller\\{name}")
}

/// A PHP exception of a failed step.
pub fn thrown(error: impl std::fmt::Display) -> Throwable {
    PhpException::new(PhpClass::Error, error.to_string()).throwable()
}

/// `new Response($content, $status)`.
pub fn response(content: &str, status: i64) -> Result<ControllerResult, Throwable> {
    let response = Response::new(Some(content), status, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `new RedirectResponse($url)`.
pub fn redirect(url: &str) -> Result<ControllerResult, Throwable> {
    let response = RedirectResponse::new(url, 302, Vec::<(&str, &str)>::new())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(Response::from(
        response,
    ))))
}

/// The action `method` of the controller `class`.
pub fn action(
    class: &str,
    method: &str,
    parameters: Vec<Parameter>,
    attributes: Vec<Value>,
    body: Body,
) -> Method {
    let name = format!("{class}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(parameters)
    .with_attributes(attributes);
    Method::new(method, unbound).with_this(body)
}

/// The program of the classes `declared`.
pub fn program(declared: impl IntoIterator<Item = Class>) -> Program {
    let mut classes = ClassRegistry::new();
    for class in declared {
        if let Err(error) = classes.declare_class(class) {
            panic!("the controllers: {error:?}");
        }
    }
    Program::new(classes, Registry::default())
}

/// `$this->$name`.
fn property(this: &Value, name: &str) -> Value {
    symfony_dependency_injection::object::downcast::<ServiceObject>(this)
        .and_then(|object| object.property(name))
        .unwrap_or_default()
}

/// A controller with its constructor's arguments as the properties
/// `names`.
fn controller(class: &str, names: &[&str], arguments: &PhpArray) -> Value {
    let mut object = ServiceObject::new(class);
    for (name, value) in names.iter().zip(arguments.values()) {
        object = object.with_property(name, value.clone());
    }
    object.into_value()
}

/// `new Greeter($greeting)`.
pub fn greeter(greeting: &str) -> Value {
    let greeting = greeting.to_owned();
    ServiceObject::new(GREETER)
        .implements(GREETER)
        .method("greet", move |_, _| Ok(Value::from(greeting.as_str())))
        .into_value()
}

/// `ConfigureContainerController::__invoke()`.
fn configure_container(this: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    let greeting = symfony_dependency_injection::service_object::call_method(
        &property(this, "greeter"),
        "greet",
        &[],
    )
    .map_err(thrown)?;
    let greeting = greeting
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned());
    response(
        &format!(
            "<html><body><p>{greeting}</p><a href=\"/configure_container\">Next</a></body></html>"
        ),
        200,
    )
}

/// The program `ConfigureContainerController` is.
pub fn configure_container_program() -> Program {
    let class = controller_class("ConfigureContainerController");
    program([Class::new(&class).with_method(action(
        &class,
        "__invoke",
        Vec::new(),
        Vec::new(),
        configure_container,
    ))])
}

/// A message without state (`FooMessage`, `BarMessage`).
#[derive(Debug)]
struct Message(&'static str);

impl PhpObject for Message {
    fn class(&self) -> &str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new FooMessage()`.
pub fn foo_message() -> Object {
    Arc::new(Message(FOO_MESSAGE))
}

/// `new BarMessage()`.
pub fn bar_message() -> Object {
    Arc::new(Message(BAR_MESSAGE))
}

/// `ChainedMessage`: the message to dispatch next.
#[derive(Debug, Default)]
pub struct ChainedMessage {
    next: Mutex<Option<Object>>,
}

impl ChainedMessage {
    /// `new ChainedMessage($next)`.
    pub fn new(next: Option<Object>) -> Arc<Self> {
        Arc::new(Self {
            next: Mutex::new(next),
        })
    }

    /// `$message->next`.
    pub fn next(&self) -> MutexGuard<'_, Option<Object>> {
        self.next.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PhpObject for ChainedMessage {
    fn class(&self) -> &'static str {
        CHAINED_MESSAGE
    }

    fn properties(&self) -> PhpArray {
        php_array!["next" => self.next().clone().map_or(Value::Null, Value::Object)]
    }
}

thread_local! {
    /// `RecordingMessageHandler::$handled`.
    static HANDLED: RefCell<Vec<Object>> = const { RefCell::new(Vec::new()) };
    /// `RecordingMessageHandler::$attempts`.
    static ATTEMPTS: Cell<i64> = const { Cell::new(0) };
    /// `RecordingMessageHandler::$failures`.
    static FAILURES: Cell<i64> = const { Cell::new(0) };
    /// `TestStateService::$clearCount`.
    static CLEAR_COUNT: Cell<i64> = const { Cell::new(0) };
}

/// `RecordingMessageHandler`: records the messages it handles, after the
/// failures it was told to have.
#[derive(Debug)]
pub struct RecordingMessageHandler;

impl RecordingMessageHandler {
    /// The test's `setUp()`: no message, no attempt, no failure.
    pub fn set_up() {
        HANDLED.with_borrow_mut(Vec::clear);
        ATTEMPTS.set(0);
        FAILURES.set(0);
    }

    /// `self::$handled`.
    pub fn handled() -> Vec<Object> {
        HANDLED.with_borrow(Clone::clone)
    }

    /// `self::$attempts`.
    pub fn attempts() -> i64 {
        ATTEMPTS.get()
    }

    /// `self::$failures = $failures`.
    pub fn set_failures(failures: i64) {
        FAILURES.set(failures);
    }
}

impl PhpObject for RecordingMessageHandler {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\RecordingMessageHandler"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("__invoke") {
            return None;
        }
        ATTEMPTS.set(ATTEMPTS.get() + 1);
        let failures = FAILURES.get();
        FAILURES.set(failures.saturating_sub(1));
        if 0 < failures {
            return Some(Err(Thrown::new("RuntimeException", "Handling failed.", 0)));
        }
        if let Some(Value::Object(message)) = arguments.first() {
            HANDLED.with_borrow_mut(|handled| handled.push(message.clone()));
        }
        Some(Ok(Value::Null))
    }
}

/// `ChainedMessageHandler`: dispatches the next message.
#[derive(Debug)]
struct ChainedMessageHandler {
    bus: Value,
}

impl PhpObject for ChainedMessageHandler {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\ChainedMessageHandler"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("__invoke") {
            return None;
        }
        let next = arguments
            .first()
            .and_then(Value::as_object)
            .and_then(|message| message.downcast_ref::<ChainedMessage>())
            .and_then(|message| message.next().clone());
        let error = |message: String| Thrown::new("Error", message, 0);
        Some(match (next, bus_of(&self.bus)) {
            (None, _) => Ok(Value::Null),
            (Some(_), None) => Err(error("The bus argument is missing.".to_owned())),
            (Some(next), Some(bus)) => bus
                .dispatch(next, Vec::new())
                .map(|_| Value::Null)
                .map_err(|e| error(e.message().to_string_lossy().into_owned())),
        })
    }
}

/// `MessengerController::dispatch($request, $message)`.
fn messenger_dispatch(this: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let request = arguments
        .first()
        .and_then(as_request)
        .ok_or_else(|| thrown("The request argument is missing."))?;
    let message = arguments.get(1).and_then(Value::to_php_string);
    let message = if message.is_some_and(|m| m.as_bytes() == b"bar") {
        bar_message()
    } else {
        foo_message()
    };
    let delay = request
        .with(|request| {
            let query = request.query();
            query
                .has("delay")
                .then(|| query.get_int("delay", 0))
                .transpose()
        })
        .map_err(thrown)?;
    let stamps = delay.map(|delay| Arc::new(DelayStamp::new(delay)) as Stamp);
    let bus =
        bus_of(&property(this, "bus")).ok_or_else(|| thrown("The bus argument is missing."))?;
    bus.dispatch(message, stamps.into_iter().collect())
        .map_err(|e| thrown(ThrowableError(e)))?;
    redirect("/messenger")
}

/// `return new Response('')`.
fn empty_response(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    response("", 200)
}

/// The program `MessengerController` is.
pub fn messenger_program() -> Program {
    let class = controller_class("MessengerController");
    program([Class::new(&class)
        .with_method(action(
            &class,
            "dispatch",
            vec![
                Parameter::new("request").typed("Symfony\\Component\\HttpFoundation\\Request"),
                Parameter::new("message").typed("string"),
            ],
            Vec::new(),
            messenger_dispatch,
        ))
        .with_method(action(
            &class,
            "idle",
            Vec::new(),
            Vec::new(),
            empty_response,
        ))])
}

/// The program `RateLimiterController` is.
pub fn rate_limiter_program() -> Program {
    let class = controller_class("RateLimiterController");
    let ticket: Body = |_, _| response("ticket", 200);
    let limit = |limiter: &str| {
        RateLimit::new(limiter, None, 1, &[]).unwrap_or_else(|e| panic!("RateLimit: {e}"))
    };
    let mut conditional = limit("tickets");
    conditional.condition = Expression::object("request.isMethod(\"POST\")");
    program([Class::new(&class)
        .with_method(action(
            &class,
            "tickets",
            Vec::new(),
            vec![Value::new_object(limit("tickets"))],
            ticket,
        ))
        .with_method(action(
            &class,
            "ownPool",
            Vec::new(),
            vec![Value::new_object(limit("own_pool"))],
            ticket,
        ))
        .with_method(action(
            &class,
            "conditional",
            Vec::new(),
            vec![Value::new_object(conditional)],
            ticket,
        ))])
}

/// `TestStateService`.
#[derive(Debug, Default)]
pub struct TestStateService {
    records: Mutex<Vec<String>>,
}

impl TestStateService {
    /// `TestStateService::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\TestServiceContainer\\TestStateService";

    /// The service `value` is.
    pub fn of(value: &Value) -> &Self {
        value
            .as_object()
            .and_then(|object| object.downcast_ref())
            .unwrap_or_else(|| panic!("a TestStateService expected"))
    }

    fn records_mut(&self) -> MutexGuard<'_, Vec<String>> {
        self.records.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `record($record)`.
    pub fn record(&self, record: impl Into<String>) {
        self.records_mut().push(record.into());
    }

    /// `getRecords()`.
    pub fn get_records(&self) -> Vec<String> {
        self.records_mut().clone()
    }

    /// `self::$clearCount`.
    pub fn clear_count() -> i64 {
        CLEAR_COUNT.get()
    }

    /// `self::$clearCount = 0`.
    pub fn reset_clear_count() {
        CLEAR_COUNT.set(0);
    }
}

impl PhpObject for TestStateService {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["record", "getRecords", "reset", "clear"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "record" => self.record(
                arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_default(|s| s.to_string_lossy().into_owned()),
            ),
            "getrecords" => {
                return Some(Ok(Value::Array(PhpArray::list(
                    self.get_records().into_iter().map(Value::from),
                ))));
            }
            "reset" => self.records_mut().clear(),
            "clear" => CLEAR_COUNT.set(CLEAR_COUNT.get() + 1),
            _ => return None,
        }
        Some(Ok(Value::Null))
    }

    fn deep_clone(&self, _cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        Ok(Arc::new(Self {
            records: Mutex::new(self.get_records()),
        }))
    }
}

/// `TestStateController::__invoke($record)`.
fn test_state(this: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let record = arguments
        .first()
        .and_then(Value::to_php_string)
        .map_or_default(|s| s.to_string_lossy().into_owned());
    TestStateService::of(&property(this, "service")).record(record);
    response("", 200)
}

/// The program `TestStateController` is.
pub fn test_state_program() -> Program {
    let class = controller_class("TestStateController");
    program([Class::new(&class).with_method(action(
        &class,
        "__invoke",
        vec![Parameter::new("record").typed("string")],
        Vec::new(),
        test_state,
    ))])
}

/// `new Subscriber('https://example.com/webhook', 'the-secret')` and `new
/// RemoteEvent($event, 'order-42', ['order' => 42])`.
fn webhook(arguments: &[Value]) -> Result<(Subscriber, RemoteEvent), Throwable> {
    let event = arguments
        .first()
        .and_then(Value::to_php_string)
        .map_or_default(|s| s.to_string_lossy().into_owned());
    let subscriber =
        Subscriber::new("https://example.com/webhook", "the-secret").map_err(thrown)?;
    Ok((
        subscriber,
        RemoteEvent::new(event, "order-42", php_array!["order" => 42]),
    ))
}

/// `WebhookSenderController::send($event)`.
fn webhook_send(this: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let (subscriber, event) = webhook(arguments)?;
    transport_of(&property(this, "transport"))
        .ok_or_else(|| thrown("The transport argument is missing."))?
        .send(&subscriber, &event)
        .map_err(thrown)?;
    redirect("/webhook-sender/sent")
}

/// `WebhookSenderController::dispatch($event)`.
fn webhook_dispatch(this: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let (subscriber, event) = webhook(arguments)?;
    bus_of(&property(this, "bus"))
        .ok_or_else(|| thrown("The bus argument is missing."))?
        .dispatch(
            Arc::new(SendWebhookMessage::new(subscriber, event)),
            Vec::new(),
        )
        .map_err(|e| thrown(ThrowableError(e)))?;
    response("", 202)
}

/// The program `WebhookSenderController` is.
pub fn webhook_sender_program() -> Program {
    let class = controller_class("WebhookSenderController");
    let event = || vec![Parameter::new("event").typed("string")];
    program([Class::new(&class)
        .with_method(action(&class, "send", event(), Vec::new(), webhook_send))
        .with_method(action(
            &class,
            "dispatch",
            event(),
            Vec::new(),
            webhook_dispatch,
        ))
        .with_method(action(
            &class,
            "sent",
            Vec::new(),
            Vec::new(),
            empty_response,
        ))])
}

/// Declares the container constructors of the controllers and the
/// services.
pub fn register_services(registry: &mut DiRegistry) {
    let controllers: [(&str, &'static [&'static str]); 5] = [
        ("ConfigureContainerController", &["greeter"]),
        ("MessengerController", &["bus"]),
        ("RateLimiterController", &[]),
        ("TestStateController", &["service"]),
        ("WebhookSenderController", &["transport", "bus"]),
    ];
    for (name, properties) in controllers {
        let class = controller_class(name);
        registry.add_implementation(
            ClassMetadata::class(&class)
                .with_constructor(move |arguments| Ok(controller(&class, properties, arguments))),
        );
    }
    registry.add_implementation(ClassMetadata::class(GREETER).with_constructor(|arguments| {
        let greeting = arguments.get(&Key::Int(0)).and_then(Value::to_php_string);
        Ok(greeter(&greeting.map_or_else(
            || "real".into(),
            |g| g.to_string_lossy().into_owned(),
        )))
    }));
    registry.add_implementation(
        ClassMetadata::class(TestStateService::CLASS)
            .with_constructor(|_| Ok(Value::new_object(TestStateService::default()))),
    );
    registry.add_implementation(
        ClassMetadata::class(&format!("{MESSENGER}RecordingMessageHandler"))
            .with_constructor(|_| Ok(Value::new_object(RecordingMessageHandler))),
    );
    registry.add_implementation(
        ClassMetadata::class(&format!("{MESSENGER}ChainedMessageHandler")).with_constructor(
            |arguments| {
                Ok(Value::new_object(ChainedMessageHandler {
                    bus: arguments.values().next().cloned().unwrap_or_default(),
                }))
            },
        ),
    );
}
