//! Upstream: symfony/messenger Tests/Middleware/TraceableMiddlewareTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{Result, thrown};
use php2rs_rustfony_messenger::middleware::{
    Middleware, MiddlewareInterface, StackInterface, StackMiddleware, StopwatchInterface,
    TraceableMiddleware, TraceableStack,
};
use symfony_stopwatch::Stopwatch;

use crate::support::dummy_message;

/// `createMock(Stopwatch::class)`: `isStarted()` answers true; records
/// the calls.
#[derive(Debug, Default)]
struct MockStopwatch {
    is_started_calls: AtomicUsize,
    starts: Mutex<Vec<(String, Option<String>)>>,
    stops: Mutex<Vec<String>>,
}

impl StopwatchInterface for MockStopwatch {
    fn start(&self, name: &str, category: Option<&str>) {
        self.starts
            .lock()
            .unwrap()
            .push((name.to_owned(), category.map(str::to_owned)));
    }

    fn is_started(&self, _name: &str) -> bool {
        self.is_started_calls.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn stop(&self, name: &str) -> Result<()> {
        self.stops.lock().unwrap().push(name.to_owned());
        Ok(())
    }
}

impl MockStopwatch {
    fn is_started_calls(&self) -> usize {
        self.is_started_calls.load(Ordering::SeqCst)
    }

    fn starts(&self) -> Vec<(String, Option<String>)> {
        self.starts.lock().unwrap().clone()
    }

    fn stops(&self) -> Vec<String> {
        self.stops.lock().unwrap().clone()
    }
}

/// PHPUnit's `matches('"%sMiddlewareInterface%s" on "command_bus"')`.
fn matches_middleware_interface(name: &str) -> bool {
    name.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix("\" on \"command_bus\""))
        .is_some_and(|class| class.contains("MiddlewareInterface") && !class.contains('\n'))
}

const CATEGORY: Option<&str> = Some("messenger.middleware");

/// The anonymous middleware that counts its calls.
#[derive(Default)]
struct CountingMiddleware {
    calls: AtomicUsize,
    stopwatch: Option<Arc<Stopwatch>>,
}

impl MiddlewareInterface for CountingMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if let Some(stopwatch) = &self.stopwatch {
            stopwatch.reset();
        }

        self.calls.fetch_add(1, Ordering::SeqCst);

        stack.next().handle(envelope, stack)
    }
}

/// `new StackMiddleware(new \ArrayIterator([null, $middleware]))`.
fn stack_of(middleware: Middleware) -> StackMiddleware {
    StackMiddleware::new(Some(Box::new(std::iter::once(middleware))))
}

#[test]
fn testHandle() {
    let bus_id = "command_bus";
    let envelope = Envelope::new(dummy_message("Hello"), Vec::new());

    let middleware = Arc::new(CountingMiddleware::default());

    let stopwatch = Arc::new(MockStopwatch::default());

    let traced = TraceableMiddleware::new(
        Arc::clone(&stopwatch) as Arc<dyn StopwatchInterface>,
        bus_id,
        None,
    );

    let stack = stack_of(Arc::clone(&middleware) as Middleware);
    traced.handle(envelope, &stack).unwrap();
    assert_eq!(1, middleware.calls.load(Ordering::SeqCst));

    assert_eq!(2, stopwatch.is_started_calls());
    let starts = stopwatch.starts();
    assert_eq!(2, starts.len());
    assert!(matches_middleware_interface(&starts[0].0));
    assert_eq!(CATEGORY, starts[0].1.as_deref());
    assert_eq!("Tail on \"command_bus\"", starts[1].0);
    assert_eq!(CATEGORY, starts[1].1.as_deref());
    assert_eq!(
        vec![
            "\"Symfony\\Component\\Messenger\\Middleware\\MiddlewareInterface@anonymous\" on \"command_bus\"",
            "Tail on \"command_bus\"",
        ],
        stopwatch.stops()
    );
}

/// `createMock(MiddlewareInterface::class)` that throws.
struct ThrowingMiddleware {
    calls: AtomicUsize,
}

impl MiddlewareInterface for ThrowingMiddleware {
    fn handle(&self, _envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(thrown("RuntimeException", "Thrown from next middleware."))
    }

    fn debug_type(&self) -> String {
        "MockObject_MiddlewareInterface_5f3a2b1c".to_owned()
    }
}

#[test]
fn testHandleWithException() {
    let bus_id = "command_bus";

    let middleware = Arc::new(ThrowingMiddleware {
        calls: AtomicUsize::new(0),
    });

    let stopwatch = Arc::new(MockStopwatch::default());

    let traced = TraceableMiddleware::new(
        Arc::clone(&stopwatch) as Arc<dyn StopwatchInterface>,
        bus_id,
        None,
    );
    let stack = stack_of(Arc::clone(&middleware) as Middleware);
    let e = traced
        .handle(Envelope::new(dummy_message("Hello"), Vec::new()), &stack)
        .unwrap_err();

    assert!(e.is_a("RuntimeException"));
    assert_eq!("Thrown from next middleware.", e.message().to_string());
    assert_eq!(1, middleware.calls.load(Ordering::SeqCst));
    // Start/stop are expected to be called once, as an exception is thrown by the next callable
    assert_eq!(1, stopwatch.is_started_calls());
    let starts = stopwatch.starts();
    assert_eq!(1, starts.len());
    assert!(matches_middleware_interface(&starts[0].0));
    assert_eq!(CATEGORY, starts[0].1.as_deref());
    let stops = stopwatch.stops();
    assert_eq!(1, stops.len());
    assert!(matches_middleware_interface(&stops[0]));
}

#[test]
fn testHandleWhenStopwatchHasBeenReset() {
    let bus_id = "command_bus";
    let envelope = Envelope::new(dummy_message("Hello"), Vec::new());

    let stopwatch = Arc::new(Stopwatch::new(false));

    let middleware = Arc::new(CountingMiddleware {
        calls: AtomicUsize::new(0),
        stopwatch: Some(Arc::clone(&stopwatch)),
    });

    let traced = TraceableMiddleware::new(stopwatch as Arc<dyn StopwatchInterface>, bus_id, None);

    let stack = stack_of(Arc::clone(&middleware) as Middleware);
    traced.handle(envelope, &stack).unwrap();
    assert_eq!(1, middleware.calls.load(Ordering::SeqCst));
}

/// `createStub(MiddlewareInterface::class)`.
struct StubMiddleware;

impl MiddlewareInterface for StubMiddleware {
    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        Ok(envelope)
    }

    fn debug_type(&self) -> String {
        "MockObject_MiddlewareInterface_5f3a2b1c".to_owned()
    }
}

/// `new StackMiddleware([null, ...$middleware])`.
fn stack_from_list(middleware: Vec<Middleware>) -> StackMiddleware {
    let mut list: Vec<Middleware> = vec![Arc::new(StubMiddleware)];
    list.extend(middleware);
    StackMiddleware::from_list(list)
}

#[test]
fn testClonedTraceableStackUnstacksIndependently() {
    let stack_middleware =
        stack_from_list(vec![Arc::new(StubMiddleware), Arc::new(StubMiddleware)]);

    let traceable_stack = TraceableStack::new(
        Box::new(stack_middleware),
        Arc::new(Stopwatch::new(false)),
        "command_bus",
        "messenger.middleware",
    );
    let cloned_stack = traceable_stack.fork();

    let traceable_stack_middleware1 = traceable_stack.next();
    let traceable_stack_middleware2 = traceable_stack.next();
    let traceable_stack_tail = traceable_stack.next();
    // assertSame($stackMiddleware, $traceableStackTail): the stack itself
    assert_eq!(
        "Symfony\\Component\\Messenger\\Middleware\\StackMiddleware",
        traceable_stack_tail.debug_type()
    );

    // unstack clonedStack independently
    let cloned_stack_middleware1 = cloned_stack.next();
    assert!(Arc::ptr_eq(
        &traceable_stack_middleware1,
        &cloned_stack_middleware1
    ));
    assert!(!Arc::ptr_eq(
        &traceable_stack_middleware2,
        &cloned_stack_middleware1
    ));

    let cloned_stack_middleware2 = cloned_stack.next();
    assert!(Arc::ptr_eq(
        &traceable_stack_middleware2,
        &cloned_stack_middleware2
    ));

    let cloned_stack_tail = cloned_stack.next();
    // assertNotSame($stackMiddleware, $clonedStackTail): a copy, at its own position
    assert!(!Arc::ptr_eq(&traceable_stack_tail, &cloned_stack_tail));
    assert_eq!(
        "Symfony\\Component\\Messenger\\Middleware\\StackMiddleware",
        cloned_stack_tail.debug_type()
    );
}

#[test]
fn testClonedTraceableStackUsesSameStopwatch() {
    let stack_middleware = stack_from_list(vec![Arc::new(StubMiddleware)]);

    let stopwatch = Arc::new(MockStopwatch::default());

    let traceable_stack = TraceableStack::new(
        Box::new(stack_middleware),
        Arc::clone(&stopwatch) as Arc<dyn StopwatchInterface>,
        "command_bus",
        "messenger.middleware",
    );
    let cloned_stack = traceable_stack.fork();

    // unstack the stacks independently
    traceable_stack.next();
    traceable_stack.next();

    cloned_stack.next();
    cloned_stack.next();

    assert_eq!(2, stopwatch.is_started_calls());
    let starts = stopwatch.starts();
    assert_eq!(4, starts.len());
    for (i, (name, category)) in starts.iter().enumerate() {
        if i % 2 == 0 {
            assert!(matches_middleware_interface(name));
        } else {
            assert_eq!("Tail on \"command_bus\"", name);
        }
        assert_eq!(CATEGORY, category.as_deref());
    }
    let stops = stopwatch.stops();
    assert_eq!(2, stops.len());
    assert!(stops.iter().all(|name| matches_middleware_interface(name)));
}
