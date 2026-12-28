//! Port of Symfony\Component\HttpKernel\Tests\EventListener\ControllerAttributesListenerTest.php.
//!
//! `ControllerAttributesController` is a set of controllers with the
//! attributes PHP reflection gives each action: the class's `#[Buz]`,
//! then the method's. The attributes `Buz`, `Qux` and `SubBuz` (which
//! extends `Buz`) are [`Attribute`] objects.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/ControllerAttributesListenerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, ResponseHandle,
};
use php2rs_rustfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use php2rs_rustfony_http_kernel::controller_attributes_listener::{
    AttributesByEvent, BeforeControllerEvent, ControllerAttributesListener,
};
use php2rs_rustfony_http_kernel::event::{
    ControllerArgumentsEvent, ControllerArgumentsMetadata, ControllerEvent, ResponseEvent,
};
use php2rs_rustfony_http_kernel::exception::{PhpClass, PhpException, Throwable, from_box};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents, KernelRef};
use php2rs_rustfony_http_kernel::recoverable_attribute::declare_recoverable;
use php2rs_rustfony_http_kernel::throwable_object::throwable_of;
use php2rs_rustfony_http_kernel::user_exception::{ExceptionClass, ParentClass, UserException};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_expression_language::expression::Expression;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_routing::condition_constants;

const BUZ: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\Buz";
const QUX: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\Qux";
const SUB_BUZ: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\SubBuz";

const BAR: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\Bar";
const RECOVERABLE_GUARD: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\RecoverableGuard";
const CHILD_RECOVERABLE_GUARD: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ChildRecoverableGuard";
const GUARD: &str = "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\Guard";

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

fn kernel() -> KernelRef {
    Arc::new(StubKernel)
}

/// An attribute object: its class and the classes it extends.
#[derive(Debug)]
struct Attribute {
    class: &'static str,
    parents: &'static [&'static str],
}

impl PhpObject for Attribute {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.parents.contains(&class)
    }
}

fn attribute(class: &'static str) -> Value {
    let parents: &'static [&'static str] = match class {
        SUB_BUZ => &[BUZ],
        CHILD_RECOVERABLE_GUARD => &[RECOVERABLE_GUARD],
        _ => &[],
    };
    Value::Object(Arc::new(Attribute { class, parents }))
}

/// `[new ControllerAttributesController(), $method]`.
fn controller(method: &str) -> Controller {
    let own: &[&'static str] = match method {
        "buzQuxAction" => &[BUZ, QUX],
        "buzAction" => &[BUZ],
        "subBuzAction" => &[SUB_BUZ],
        _ => &[],
    };
    let attributes = std::iter::once(attribute(BUZ)).chain(own.iter().map(|c| attribute(c)));
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(format!(
            "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\ControllerAttributesController::{method}"
        ))
        .with_attributes(attributes)
}

/// `createListener($attributesWithListenersByEvent)`.
fn create_listener(
    attributes_with_listeners_by_event: Option<AttributesByEvent>,
) -> ControllerAttributesListener {
    let both = || vec![BUZ.to_owned(), QUX.to_owned()];
    ControllerAttributesListener::new(attributes_with_listeners_by_event.unwrap_or_else(|| {
        vec![
            (KernelEvents::CONTROLLER.to_owned(), both()),
            (KernelEvents::CONTROLLER_ARGUMENTS.to_owned(), both()),
            (KernelEvents::VIEW.to_owned(), both()),
            (KernelEvents::RESPONSE.to_owned(), both()),
            (KernelEvents::FINISH_REQUEST.to_owned(), both()),
        ]
    }))
}

/// `createControllerArgumentsEvent($method)`.
fn create_controller_arguments_event(method: &str) -> ControllerArgumentsEvent {
    ControllerArgumentsEvent::with_controller(
        kernel(),
        controller(method),
        Vec::new(),
        Handle::new(Request::default()),
        Some(MAIN_REQUEST),
    )
}

/// `createResponseEvent($method)`.
fn create_response_event(method: &str) -> ResponseEvent {
    let request = Handle::new(Request::default());
    let controller_event = ControllerEvent::new(
        kernel(),
        controller(method),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let controller_arguments_event = ControllerArgumentsEvent::new(
        kernel(),
        controller_event.clone(),
        Vec::new(),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let controller_metadata =
        ControllerArgumentsMetadata::new(controller_event, controller_arguments_event);

    ResponseEvent::new(
        kernel(),
        request,
        MAIN_REQUEST,
        Handle::new(Response::default()),
        Some(controller_metadata),
    )
}

type Names = Arc<Mutex<Vec<String>>>;

/// `static function ($event, $name) use (&$dispatchedEvents) { $dispatchedEvents[] = $name; }`.
fn record(dispatcher: &EventDispatcher, event: &str, names: &Names) {
    let names = names.clone();
    dispatcher
        .add_listener(
            event,
            Listener::closure(move |_, name, _| {
                names.lock().unwrap().push(name.to_owned());
                Ok(())
            }),
            0,
        )
        .unwrap();
}

fn name(event: &str, class: &str) -> String {
    format!("{event}.{class}")
}

fn names(names: &Names) -> Vec<String> {
    names.lock().unwrap().clone()
}

#[test]
fn testOnKernelControllerArgumentsDispatchesEventsForEachAttribute() {
    let dispatched_events = Names::default();

    let dispatcher = EventDispatcher::new();
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
        &dispatched_events,
    );
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER_ARGUMENTS, QUX),
        &dispatched_events,
    );

    let listener = create_listener(None);
    let event = BeforeControllerEvent::ControllerArguments(create_controller_arguments_event(
        "buzQuxAction",
    ));

    listener
        .before_controller(&event, KernelEvents::CONTROLLER_ARGUMENTS, &dispatcher)
        .unwrap();

    assert_eq!(
        vec![
            name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
            name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
            name(KernelEvents::CONTROLLER_ARGUMENTS, QUX),
        ],
        names(&dispatched_events)
    );
}

#[test]
fn testOnKernelResponseDispatchesEventsInReverseOrder() {
    let dispatched_events = Names::default();

    let dispatcher = EventDispatcher::new();
    record(
        &dispatcher,
        &name(KernelEvents::RESPONSE, BUZ),
        &dispatched_events,
    );
    record(
        &dispatcher,
        &name(KernelEvents::RESPONSE, QUX),
        &dispatched_events,
    );

    let listener = create_listener(None);
    let mut event = create_response_event("buzQuxAction");

    listener
        .after_controller(&mut event, KernelEvents::RESPONSE, &dispatcher)
        .unwrap();

    assert_eq!(
        vec![
            name(KernelEvents::RESPONSE, QUX),
            name(KernelEvents::RESPONSE, BUZ),
            name(KernelEvents::RESPONSE, BUZ),
        ],
        names(&dispatched_events)
    );
}

#[test]
fn testOnKernelResponseDoesNothingWhenNoControllerEvent() {
    let dispatched_events = Names::default();

    let dispatcher = EventDispatcher::new();
    record(
        &dispatcher,
        &name(KernelEvents::RESPONSE, BUZ),
        &dispatched_events,
    );

    let listener = create_listener(None);

    let mut event = ResponseEvent::new(
        kernel(),
        Handle::new(Request::default()),
        MAIN_REQUEST,
        Handle::new(Response::default()),
        None,
    );

    listener
        .after_controller(&mut event, KernelEvents::RESPONSE, &dispatcher)
        .unwrap();

    assert_eq!(Vec::<String>::new(), names(&dispatched_events));
}

#[test]
fn testDispatchedEventIsTheSameInstance() {
    let captured_events: Arc<Mutex<Vec<ControllerAttributeEvent>>> = Arc::default();

    let dispatcher = EventDispatcher::new();
    let captured = captured_events.clone();
    dispatcher
        .add_listener(
            &name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_ref::<ControllerAttributeEvent>()
                    .ok_or("not a ControllerAttributeEvent")?;
                captured.lock().unwrap().push(event.clone());
                Ok(())
            }),
            0,
        )
        .unwrap();

    let listener = create_listener(None);
    let event = create_controller_arguments_event("buzAction");

    listener
        .before_controller(
            &BeforeControllerEvent::ControllerArguments(event.clone()),
            KernelEvents::CONTROLLER_ARGUMENTS,
            &dispatcher,
        )
        .unwrap();

    let captured = captured_events.lock().unwrap();
    assert_eq!(2, captured.len());
    for attribute_event in captured.iter() {
        let AttributeKernelEvent::ControllerArguments(kernel_event) = &attribute_event.kernel_event
        else {
            panic!("not a ControllerArgumentsEvent");
        };
        assert!(kernel_event.same(&event));
    }
}

#[test]
fn testClassLevelAttributesAreIncluded() {
    let dispatched_events = Names::default();

    let dispatcher = EventDispatcher::new();
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
        &dispatched_events,
    );

    let listener = create_listener(None);
    let event = BeforeControllerEvent::ControllerArguments(create_controller_arguments_event(
        "noAttributeAction",
    ));

    listener
        .before_controller(&event, KernelEvents::CONTROLLER_ARGUMENTS, &dispatcher)
        .unwrap();

    assert_eq!(
        vec![name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ)],
        names(&dispatched_events)
    );
}

#[test]
fn testBeforeControllerDispatchesParentAttributeListeners() {
    let dispatched_events = Names::default();

    let dispatcher = EventDispatcher::new();
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
        &dispatched_events,
    );

    let listener = create_listener(Some(vec![(
        KernelEvents::CONTROLLER_ARGUMENTS.to_owned(),
        vec![BUZ.to_owned()],
    )]));
    let event = BeforeControllerEvent::ControllerArguments(create_controller_arguments_event(
        "subBuzAction",
    ));

    listener
        .before_controller(&event, KernelEvents::CONTROLLER_ARGUMENTS, &dispatcher)
        .unwrap();

    assert_eq!(
        vec![
            name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
            name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
        ],
        names(&dispatched_events)
    );
}

#[test]
fn testBeforeControllerSkipsWhenNoAttributeListenersAreRegistered() {
    let dispatched_events = Names::default();

    let dispatcher = EventDispatcher::new();
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
        &dispatched_events,
    );

    let listener = create_listener(Some(Vec::new()));
    let event =
        BeforeControllerEvent::ControllerArguments(create_controller_arguments_event("buzAction"));

    listener
        .before_controller(&event, KernelEvents::CONTROLLER_ARGUMENTS, &dispatcher)
        .unwrap();

    assert_eq!(Vec::<String>::new(), names(&dispatched_events));
}

/// The listener (priority -1) that swaps the controller for
/// `buzQuxAction` the first time.
fn swap_once(dispatcher: &EventDispatcher, event: &str) {
    let original_controller_set = Arc::new(Mutex::new(false));
    dispatcher
        .add_listener(
            event,
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_ref::<ControllerAttributeEvent>()
                    .ok_or("not a ControllerAttributeEvent")?;
                let mut set = original_controller_set.lock().unwrap();
                if !*set {
                    match &event.kernel_event {
                        AttributeKernelEvent::Controller(e) => {
                            e.set_controller(controller("buzQuxAction"), None);
                        }
                        AttributeKernelEvent::ControllerArguments(e) => {
                            e.set_controller(controller("buzQuxAction"), None);
                        }
                        _ => return Err("not a controller event".into()),
                    }
                    *set = true;
                }
                Ok(())
            }),
            -1,
        )
        .unwrap();
}

#[test]
fn testOnKernelControllerHandlesControllerChanges() {
    let dispatched_events = Names::default();

    let dispatcher = EventDispatcher::new();
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER, BUZ),
        &dispatched_events,
    );
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER, QUX),
        &dispatched_events,
    );
    swap_once(&dispatcher, &name(KernelEvents::CONTROLLER, BUZ));

    let listener = create_listener(None);

    let event = ControllerEvent::new(
        kernel(),
        controller("buzAction"),
        Handle::new(Request::default()),
        Some(MAIN_REQUEST),
    );

    listener
        .before_controller(
            &BeforeControllerEvent::Controller(event),
            KernelEvents::CONTROLLER,
            &dispatcher,
        )
        .unwrap();

    assert!(names(&dispatched_events).contains(&name(KernelEvents::CONTROLLER, QUX)));
}

#[test]
fn testOnKernelControllerArgumentsHandlesControllerChanges() {
    let dispatched_events = Names::default();

    let dispatcher = EventDispatcher::new();
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ),
        &dispatched_events,
    );
    record(
        &dispatcher,
        &name(KernelEvents::CONTROLLER_ARGUMENTS, QUX),
        &dispatched_events,
    );

    let listener = create_listener(None);
    let event = create_controller_arguments_event("buzAction");

    swap_once(&dispatcher, &name(KernelEvents::CONTROLLER_ARGUMENTS, BUZ));

    listener
        .before_controller(
            &BeforeControllerEvent::ControllerArguments(event),
            KernelEvents::CONTROLLER_ARGUMENTS,
            &dispatcher,
        )
        .unwrap();

    assert!(names(&dispatched_events).contains(&name(KernelEvents::CONTROLLER_ARGUMENTS, QUX)));
}

/// `new ControllerEvent($kernel, $controller, new Request(),
/// HttpKernelInterface::MAIN_REQUEST)`.
fn controller_event(controller: Controller, request: &RequestHandle) -> BeforeControllerEvent {
    BeforeControllerEvent::Controller(ControllerEvent::new(
        kernel(),
        controller,
        request.clone(),
        Some(MAIN_REQUEST),
    ))
}

#[test]
fn testDefaultExpressionLanguageAllowsAnyConstant() {
    // Rust has no PHP_VERSION: an application defines its constants
    condition_constants::define(|constants| {
        constants.define("PHP_VERSION", Value::string("8.4.27"));
    });
    let result = Arc::new(Mutex::new(Value::Null));
    let evaluated = Arc::clone(&result);
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            &name(KernelEvents::CONTROLLER, BUZ),
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_ref::<ControllerAttributeEvent>()
                    .ok_or("not a ControllerAttributeEvent")?;
                *evaluated.lock().unwrap() =
                    event.evaluate(&Expression::object("constant(\"PHP_VERSION\")"), None)?;
                Ok(())
            }),
            0,
        )
        .unwrap();

    let event = controller_event(controller("buzAction"), &Handle::new(Request::default()));
    create_listener(None)
        .before_controller(&event, KernelEvents::CONTROLLER, &dispatcher)
        .unwrap();

    assert_eq!(Value::string("8.4.27"), *result.lock().unwrap());
}

#[test]
fn testClosuresGetTheirOwnAttributes() {
    let listener = create_listener(Some(AttributesByEvent::new()));
    let bar =
        |value: &str| Value::new_object(GenericObject::new(BAR, php_array! { "foo" => value }));
    let mut attributes = Vec::new();

    for value in ["a", "b"] {
        let closure = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
            .with_attributes([bar(value)]);
        // `$closure` and `[$closure, '__invoke']`
        for controller in [closure.clone(), closure] {
            let event = ControllerEvent::new(
                kernel(),
                controller,
                Handle::new(Request::default()),
                Some(MAIN_REQUEST),
            );
            listener
                .before_controller(
                    &BeforeControllerEvent::Controller(event.clone()),
                    KernelEvents::CONTROLLER,
                    &EventDispatcher::new(),
                )
                .unwrap();
            attributes.push(Value::Array(event.get_attributes(Some("*"))));
        }
    }

    let expected = ["a", "a", "b", "b"].map(|value| Value::Array(PhpArray::list([bar(value)])));
    assert!(php2rs_compatibility_tools::value::compare::loose_equals(
        &Value::Array(PhpArray::list(expected)),
        &Value::Array(PhpArray::list(attributes))
    ));
}

#[test]
fn testAttributesPassedWithTheControllerDoNotReplaceTheDeclaredOnes() {
    let dispatched_events = Names::default();
    let dispatcher = EventDispatcher::new();
    for class in [BUZ, QUX] {
        record(
            &dispatcher,
            &name(KernelEvents::CONTROLLER, class),
            &dispatched_events,
        );
    }
    let listener = create_listener(None);

    let event = ControllerEvent::new(
        kernel(),
        Controller::new(|_| Ok(ControllerResult::Value(Value::Null))),
        Handle::new(Request::default()),
        Some(MAIN_REQUEST),
    );
    event.set_controller(
        controller("buzAction"),
        Some(PhpArray::list([attribute(QUX)])),
    );
    for event in [
        BeforeControllerEvent::Controller(event),
        controller_event(controller("buzAction"), &Handle::new(Request::default())),
    ] {
        listener
            .before_controller(&event, KernelEvents::CONTROLLER, &dispatcher)
            .unwrap();
    }

    assert_eq!(
        [QUX, BUZ, BUZ].map(|class| name(KernelEvents::CONTROLLER, class)),
        names(&dispatched_events).as_slice()
    );
}

// --- Recoverable attributes ---

/// `new \\DomainException()`, or `new \\RangeException()`.
fn exception(class: &'static str, parent: PhpClass) -> Throwable {
    let class = ExceptionClass::new(class).extends(ParentClass::Builtin(parent));
    UserException::new(Arc::new(class), "").throwable()
}

fn domain_exception() -> Throwable {
    exception("DomainException", PhpClass::LogicException)
}

/// `#[$attributes] static fn ($type $exception = null) => null`.
fn guarded(attributes: &[&'static str], type_name: &str) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_attributes(attributes.iter().map(|class| attribute(class)))
        .with_parameters([Parameter::new("exception")
            .typed(type_name)
            .nullable()
            .with_default(Value::Null)])
}

/// `createGuardedArgumentsEvent($controller)`.
fn guarded_arguments_event(controller: Controller) -> ControllerArgumentsEvent {
    ControllerArgumentsEvent::with_controller(
        kernel(),
        controller,
        vec![Value::Null],
        Handle::new(Request::default()),
        Some(MAIN_REQUEST),
    )
}

/// `createGuardListener()`.
fn guard_listener() -> ControllerAttributesListener {
    declare_recoverable(RECOVERABLE_GUARD, &["DomainException"]);
    let guards = || vec![RECOVERABLE_GUARD.to_owned(), GUARD.to_owned()];
    ControllerAttributesListener::new(vec![
        (KernelEvents::CONTROLLER.to_owned(), guards()),
        (KernelEvents::CONTROLLER_ARGUMENTS.to_owned(), guards()),
    ])
}

/// `createFailingDispatcher($eventName, ...$failures)`: each guard
/// dispatched throws the next failure.
fn failing_dispatcher(event_name: &str, failures: &[&Throwable]) -> EventDispatcher {
    let failures: Arc<Mutex<Vec<Throwable>>> = Arc::new(Mutex::new(
        failures.iter().rev().map(|f| Arc::clone(f)).collect(),
    ));
    let dispatcher = EventDispatcher::new();
    for class in [RECOVERABLE_GUARD, GUARD] {
        let failures = Arc::clone(&failures);
        dispatcher
            .add_listener(
                &name(event_name, class),
                Listener::closure(move |_, _, _| {
                    let failure = failures.lock().unwrap().pop().ok_or("no failure left")?;
                    Err(Box::new(failure))
                }),
                0,
            )
            .unwrap();
    }
    dispatcher
}

/// Runs the guard listener on a `kernel.controller_arguments` event whose
/// guards throw `failures`: the arguments, or what the listener throws.
fn guard_arguments(
    attributes: &[&'static str],
    type_name: &str,
    failures: &[&Throwable],
) -> Result<Vec<Value>, Throwable> {
    let event = guarded_arguments_event(guarded(attributes, type_name));
    guard_listener()
        .before_controller(
            &BeforeControllerEvent::ControllerArguments(event.clone()),
            KernelEvents::CONTROLLER_ARGUMENTS,
            &failing_dispatcher(KernelEvents::CONTROLLER_ARGUMENTS, failures),
        )
        .map_err(from_box)?;
    Ok(event.get_arguments())
}

/// The same on a `kernel.controller` event.
fn guard_controller(
    listener: &ControllerAttributesListener,
    controller: Controller,
    request: &RequestHandle,
    failure: &Throwable,
) -> Result<(), Throwable> {
    listener
        .before_controller(
            &controller_event(controller, request),
            KernelEvents::CONTROLLER,
            &failing_dispatcher(KernelEvents::CONTROLLER, &[failure]),
        )
        .map_err(from_box)
}

/// `assertSame([$failure], $event->getArguments())`.
#[track_caller]
fn assert_passed(failure: &Throwable, arguments: &[Value]) {
    assert_eq!(1, arguments.len());
    let passed = throwable_of(&arguments[0]).unwrap();
    assert!(Arc::ptr_eq(failure, &passed), "{passed:?}");
}

/// `$this->expectExceptionObject($failure)`.
#[track_caller]
fn assert_thrown<T: std::fmt::Debug>(failure: &Throwable, result: Result<T, Throwable>) {
    let thrown = result.unwrap_err();
    assert!(Arc::ptr_eq(failure, &thrown), "{thrown:?}");
}

#[test]
fn testFailureOfARecoverableAttributeIsPassedToTheControllerParameterTypedToReceiveIt() {
    let failure = domain_exception();
    let arguments = guard_arguments(
        &[RECOVERABLE_GUARD],
        "RangeException|DomainException|null",
        &[&failure],
    );
    assert_passed(&failure, &arguments.unwrap());
}

#[test]
fn testFirstRecoverableExceptionOfTheChainIsPassed() {
    let previous = domain_exception();
    let failure = PhpException::new(PhpClass::RuntimeException, "")
        .with_previous(Arc::clone(&previous))
        .throwable();
    let arguments = guard_arguments(&[RECOVERABLE_GUARD], "DomainException", &[&failure]);
    assert_passed(&previous, &arguments.unwrap());
}

#[test]
fn testFailureIsThrownWhenTheParameterTypeIsBroaderThanTheRecoverableExceptions() {
    let failure = domain_exception();
    assert_thrown(
        &failure,
        guard_arguments(&[RECOVERABLE_GUARD], "Exception", &[&failure]),
    );
}

#[test]
fn testFailureBeforeTheArgumentsAreResolvedIsThrownWhenTheParameterTypeIsBroaderThanTheRecoverableExceptions()
 {
    let failure = domain_exception();
    let result = guard_controller(
        &guard_listener(),
        guarded(&[RECOVERABLE_GUARD], "Exception"),
        &Handle::new(Request::default()),
        &failure,
    );
    assert_thrown(&failure, result);
}

#[test]
fn testFailureIsThrownWhenNoParameterIsTypedToReceiveIt() {
    let failure = domain_exception();
    assert_thrown(
        &failure,
        guard_arguments(&[RECOVERABLE_GUARD], "RangeException", &[&failure]),
    );
}

#[test]
fn testAttributeExtendingARecoverableOneIsRecoverable() {
    let failure = domain_exception();
    let arguments = guard_arguments(&[CHILD_RECOVERABLE_GUARD], "DomainException", &[&failure]);
    assert_passed(&failure, &arguments.unwrap());
}

#[test]
fn testFailureOfANonRecoverableAttributeIsThrown() {
    let failure = domain_exception();
    assert_thrown(
        &failure,
        guard_arguments(&[GUARD], "DomainException", &[&failure]),
    );
}

#[test]
fn testFailureNotDeclaredAsRecoverableIsThrown() {
    let failure = PhpException::new(PhpClass::RuntimeException, "").throwable();
    assert_thrown(
        &failure,
        guard_arguments(&[RECOVERABLE_GUARD], "Throwable", &[&failure]),
    );
}

#[test]
fn testFailureIsThrownOnceTheParameterReceivedAnotherOne() {
    let second = domain_exception();
    assert_thrown(
        &second,
        guard_arguments(
            &[RECOVERABLE_GUARD, RECOVERABLE_GUARD],
            "DomainException",
            &[&domain_exception(), &second],
        ),
    );
}

#[test]
fn testFailureBeforeTheArgumentsAreResolvedIsPassedOnceTheyAre() {
    let failure = domain_exception();
    let controller = guarded(&[RECOVERABLE_GUARD], "DomainException");
    let request = Handle::new(Request::default());
    let listener = guard_listener();

    guard_controller(&listener, controller.clone(), &request, &failure).unwrap();

    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        controller,
        vec![Value::Null],
        request,
        Some(MAIN_REQUEST),
    );
    listener
        .before_controller(
            &BeforeControllerEvent::ControllerArguments(event.clone()),
            KernelEvents::CONTROLLER_ARGUMENTS,
            &EventDispatcher::new(),
        )
        .unwrap();

    assert_passed(&failure, &event.get_arguments());
}

#[test]
fn testFailureBeforeTheArgumentsAreResolvedIsThrownWhenNoParameterIsTypedToReceiveIt() {
    let failure = domain_exception();
    let result = guard_controller(
        &guard_listener(),
        guarded(&[RECOVERABLE_GUARD], "RangeException"),
        &Handle::new(Request::default()),
        &failure,
    );
    assert_thrown(&failure, result);
}
