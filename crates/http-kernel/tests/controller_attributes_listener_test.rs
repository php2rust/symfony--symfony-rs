//! Port of Symfony\Component\HttpKernel\Tests\EventListener\ControllerAttributesListenerTest.php.
//!
//! `ControllerAttributesController` is a set of controllers with the
//! attributes PHP reflection gives each action: the class's `#[Buz]`,
//! then the method's. The attributes `Buz`, `Qux` and `SubBuz` (which
//! extends `Buz`) are [`Attribute`] objects.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/ControllerAttributesListenerTest.php

use std::sync::{Arc, Mutex};

use php_value::{Handle, PhpArray, PhpObject, Value};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::controller_attributes_listener::{
    AttributesByEvent, BeforeControllerEvent, ControllerAttributesListener,
};
use symfony_http_kernel::event::{
    ControllerArgumentsEvent, ControllerArgumentsMetadata, ControllerEvent, ResponseEvent,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents, KernelRef};

const BUZ: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\Buz";
const QUX: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\Qux";
const SUB_BUZ: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\SubBuz";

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
    let parents: &'static [&'static str] = if class == SUB_BUZ { &[BUZ] } else { &[] };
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
