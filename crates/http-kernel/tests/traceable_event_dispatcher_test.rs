//! Port of Symfony\Component\HttpKernel\Tests\Debug\TraceableEventDispatcherTest.php.
//!
//! The mocked `Stopwatch` methods are a `StopwatchSubclass` that counts
//! its calls (`stopSection()` calls `stop()` through it, as PHP's
//! `$this->stop()` reaches the mock).
//!
//! Upstream: symfony/http-kernel Tests/Debug/TraceableEventDispatcherTest.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_http_kernel::controller::{
    ArgumentResolverInterface, Controller, ControllerResolverInterface, ControllerResult, Parameter,
};
use php2rs_rustfony_http_kernel::debug::traceable_event_dispatcher::traceable_event_dispatcher;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface, Options, TerminableInterface,
};
use symfony_event_dispatcher::debug::Options as TraceableOptions;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface, Event, EventDispatcher, EventDispatcherInterface, Listener,
    ListenerIntrospectionInterface,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_stopwatch::{Stopwatch, StopwatchEvent, StopwatchSubclass, SystemHost};

/// The mocked `ControllerResolverInterface`: `getController()` (counted)
/// gives `fn () => new Response()`.
#[derive(Default)]
struct Resolver(AtomicUsize);

impl ControllerResolverInterface for Resolver {
    fn get_controller(&self, _: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Some(Controller::new(|_| {
            Ok(ControllerResult::Response(Handle::new(Response::default())))
        })))
    }
}

/// The mocked `ArgumentResolverInterface`: `getArguments()` (counted)
/// gives `[]`.
#[derive(Default)]
struct Arguments(AtomicUsize);

impl ArgumentResolverInterface for Arguments {
    fn get_arguments(
        &self,
        _: &RequestHandle,
        _: &Controller,
        _: &[Parameter],
    ) -> Result<Vec<Value>, Throwable> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    }
}

/// Whether `stop()` is mocked too (`onlyMethods(['isStarted', 'stop'])`).
#[derive(PartialEq, Eq)]
enum Stop {
    Real,
    Mocked,
}

/// The mocked `Stopwatch`: `isStarted()` answers `started`, and a mocked
/// `stop()` does nothing; both count their calls.
struct StopwatchMock {
    started: bool,
    stop: Stop,
    is_started_calls: AtomicUsize,
    stop_calls: AtomicUsize,
}

impl StopwatchMock {
    fn new(started: bool, stop: Stop) -> Arc<Self> {
        Arc::new(Self {
            started,
            stop,
            is_started_calls: AtomicUsize::new(0),
            stop_calls: AtomicUsize::new(0),
        })
    }
}

impl StopwatchSubclass for StopwatchMock {
    fn is_started(&self, _: &str) -> Option<bool> {
        self.is_started_calls.fetch_add(1, Ordering::SeqCst);
        Some(self.started)
    }

    fn stop(&self, _: &str) -> Option<Result<StopwatchEvent, symfony_stopwatch::LogicException>> {
        if self.stop == Stop::Real {
            return None;
        }
        self.stop_calls.fetch_add(1, Ordering::SeqCst);
        // the mock's return value: a new event
        Some(Ok(StopwatchEvent::new(
            Arc::new(SystemHost),
            0.0,
            None,
            false,
            None,
        )))
    }
}

/// `getHttpKernel($dispatcher)`, with its mocked resolvers.
fn http_kernel(
    dispatcher: Arc<dyn ContractsEventDispatcherInterface>,
) -> (Arc<HttpKernel>, Arc<Resolver>, Arc<Arguments>) {
    let resolver = Arc::new(Resolver::default());
    let arguments = Arc::new(Arguments::default());
    let kernel = HttpKernel::new(
        dispatcher,
        resolver.clone(),
        Options {
            request_stack: Some(RequestStack::default()),
            argument_resolver: arguments.clone(),
            handle_all_throwables: false,
        },
    );
    (kernel, resolver, arguments)
}

fn dispatcher(stopwatch: Stopwatch) -> Arc<dyn ContractsEventDispatcherInterface> {
    traceable_event_dispatcher(
        EventDispatcher::new(),
        Arc::new(stopwatch),
        TraceableOptions::default(),
        None,
    )
}

fn request() -> RequestHandle {
    Handle::new(Request::create("/").unwrap())
}

/// `expects($this->once())` of both resolvers.
fn resolved_once(resolver: &Resolver, arguments: &Arguments) -> (usize, usize) {
    (
        resolver.0.load(Ordering::SeqCst),
        arguments.0.load(Ordering::SeqCst),
    )
}

#[test]
fn testStopwatchSections() {
    let stopwatch = Arc::new(Stopwatch::new(false));
    let dispatcher = traceable_event_dispatcher(
        EventDispatcher::new(),
        stopwatch.clone(),
        TraceableOptions::default(),
        None,
    );
    let (kernel, resolver, arguments) = http_kernel(dispatcher);
    let request = request();
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();
    kernel.terminate(&request, &response).unwrap();

    let token = request.with(|r| r.attributes().get("_stopwatch_token", Value::Null));
    let events: Vec<String> = stopwatch
        .get_section_events(&token.to_php_string().unwrap().to_string_lossy())
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        (
            vec![
                "__section__",
                "kernel.request",
                "kernel.controller",
                "kernel.controller_arguments",
                "controller",
                "kernel.response",
                "kernel.terminate",
            ],
            (1, 1),
        ),
        (
            events.iter().map(String::as_str).collect::<Vec<_>>(),
            resolved_once(&resolver, &arguments),
        )
    );
}

#[test]
fn testStopwatchCheckControllerOnRequestEvent() {
    let mock = StopwatchMock::new(false, Stop::Real);
    let dispatcher = dispatcher(Stopwatch::new(false).with_subclass(mock.clone()));

    let (kernel, resolver, arguments) = http_kernel(dispatcher);
    kernel
        .handle(&request(), <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(
        (1, (1, 1)),
        (
            mock.is_started_calls.load(Ordering::SeqCst),
            resolved_once(&resolver, &arguments),
        )
    );
}

#[test]
fn testStopwatchStopControllerOnRequestEvent() {
    let mock = StopwatchMock::new(true, Stop::Mocked);
    let dispatcher = dispatcher(Stopwatch::new(false).with_subclass(mock.clone()));

    let (kernel, resolver, arguments) = http_kernel(dispatcher);
    kernel
        .handle(&request(), <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();

    assert_eq!(
        (1, 3, (1, 1)),
        (
            mock.is_started_calls.load(Ordering::SeqCst),
            mock.stop_calls.load(Ordering::SeqCst),
            resolved_once(&resolver, &arguments),
        )
    );
}

#[test]
fn testAddListenerNested() {
    let called1 = Arc::new(AtomicBool::new(false));
    let called2 = Arc::new(AtomicBool::new(false));
    let dispatcher = traceable_event_dispatcher(
        EventDispatcher::new(),
        Arc::new(Stopwatch::new(false)),
        TraceableOptions::default(),
        None,
    );
    let listener = {
        let called1 = called1.clone();
        let called2 = called2.clone();
        Listener::closure(move |_, _, dispatcher| {
            called1.store(true, Ordering::SeqCst);
            let called2 = called2.clone();
            dispatcher.add_listener(
                "my-event",
                Listener::closure(move |_, _, _| {
                    called2.store(true, Ordering::SeqCst);
                    Ok(())
                }),
                0,
            )?;
            Ok(())
        })
    };
    dispatcher.add_listener("my-event", listener, 0).unwrap();
    dispatcher
        .dispatch(&mut Event::new(), Some("my-event"))
        .unwrap();
    let after_first = (
        called1.load(Ordering::SeqCst),
        called2.load(Ordering::SeqCst),
    );
    dispatcher
        .dispatch(&mut Event::new(), Some("my-event"))
        .unwrap();

    assert_eq!(
        ((true, false), true),
        (after_first, called2.load(Ordering::SeqCst))
    );
}

#[test]
fn testListenerCanRemoveItselfWhenExecuted() {
    let event_dispatcher = traceable_event_dispatcher(
        EventDispatcher::new(),
        Arc::new(Stopwatch::new(false)),
        TraceableOptions::default(),
        None,
    );
    let this: Arc<OnceLock<Listener>> = Arc::default();
    let listener1 = {
        let this = this.clone();
        Listener::closure(move |_, _, dispatcher| {
            if let Some(listener1) = this.get() {
                dispatcher.remove_listener("foo", listener1)?;
            }
            Ok(())
        })
    };
    let _ = this.set(listener1.clone());
    event_dispatcher.add_listener("foo", listener1, 0).unwrap();
    event_dispatcher
        .add_listener("foo", Listener::closure(|_, _, _| Ok(())), 0)
        .unwrap();
    event_dispatcher
        .dispatch(&mut Event::new(), Some("foo"))
        .unwrap();

    assert_eq!(
        1,
        event_dispatcher.get_listeners("foo").len(),
        "expected listener1 to be removed"
    );
}
