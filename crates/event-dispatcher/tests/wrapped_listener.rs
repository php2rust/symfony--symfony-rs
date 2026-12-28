//! Debug/WrappedListenerTest.php at symfony/event-dispatcher
//! v8.2.2. Names and assertions are
//! PHPUnit's.
//!
//! testListenerDescription and testInfoHoldsTheCallableOfTheListener keep
//! the provider rows this port can express. Those naming a static method
//! by strings (`['FooListener', 'listenStatic']`,
//! `['FooListener', 'invalidMethod']` and `\Closure::fromCallable` of the
//! static method) have no Rust form.
//! testStubIsBuiltOnFirstUse is about PHP's lazy ghost of a `ClassStub`:
//! here the stub is the string it is made from, so only its text is
//! checked.
//! testStopwatchEventIsStoppedWhenListenerThrows checks a real Stopwatch
//! instead of a mocked `StopwatchEvent`.
//!
//! Upstream: symfony/event-dispatcher Tests/Debug/WrappedListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_event_dispatcher::debug::WrappedListener;
use php2rs_rustfony_event_dispatcher::{
    Callable, Closure, Event, EventDispatcher, EventDispatcherInterface, EventObject, Factory,
    Listener, Object, Throwable, UndefinedMethod,
};
use symfony_stopwatch::Stopwatch;

const FOO_LISTENER: &str = "Symfony\\Component\\EventDispatcher\\Tests\\Debug\\FooListener";

struct FooListener;
impl Callable for FooListener {
    fn class(&self) -> &'static str {
        FOO_LISTENER
    }
    fn call(
        &self,
        method: &str,
        _: &mut dyn EventObject,
        _: &str,
        _: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "listen" | "__invoke" => Ok(()),
            _ => Err(UndefinedMethod::error(self.class(), method)),
        }
    }
}

fn foo() -> Object {
    Arc::new(FooListener)
}

fn provide_listeners_to_describe() -> Vec<(Listener, String)> {
    vec![
        (
            Listener::Invokable(foo()),
            format!("{FOO_LISTENER}::__invoke"),
        ),
        (
            Listener::Method(foo(), "listen"),
            format!("{FOO_LISTENER}::listen"),
        ),
        (
            Listener::function("var_dump", |_, _, _| Ok(())),
            "var_dump".to_owned(),
        ),
        (Listener::closure(|_, _, _| Ok(())), "closure".to_owned()),
        (
            Closure::from_method(foo(), "listen").into(),
            format!("{FOO_LISTENER}::listen"),
        ),
        // \Closure::fromCallable(static function () {})
        (Listener::closure(|_, _, _| Ok(())), "closure".to_owned()),
        (
            Listener::Lazy(Factory::named(FOO_LISTENER, foo), "listen"),
            format!("{FOO_LISTENER}::listen"),
        ),
    ]
}

#[test]
fn testListenerDescription() {
    for (listener, expected) in provide_listeners_to_describe() {
        let dispatcher: Arc<dyn EventDispatcherInterface> = Arc::new(EventDispatcher::new());
        let wrapped_listener = WrappedListener::new(
            listener,
            None,
            Arc::new(Stopwatch::new(false)),
            Some(Arc::downgrade(&dispatcher)),
            None,
        );

        assert_eq!(expected, wrapped_listener.get_pretty());
    }
}

fn provide_listeners_with_callable() -> Vec<(Listener, Option<String>)> {
    vec![
        (
            Listener::Invokable(foo()),
            Some(format!("{FOO_LISTENER}::__invoke")),
        ),
        (
            Listener::Method(foo(), "listen"),
            Some(format!("{FOO_LISTENER}::listen")),
        ),
        (
            Listener::function("var_dump", |_, _, _| Ok(())),
            Some("var_dump".to_owned()),
        ),
        (
            Listener::Lazy(Factory::named(FOO_LISTENER, foo), "listen"),
            Some(format!("{FOO_LISTENER}::listen")),
        ),
        (Listener::closure(|_, _, _| Ok(())), None),
    ]
}

#[test]
fn testInfoHoldsTheCallableOfTheListener() {
    for (listener, expected) in provide_listeners_with_callable() {
        let dispatcher: Arc<dyn EventDispatcherInterface> = Arc::new(EventDispatcher::new());
        let wrapped_listener = WrappedListener::new(
            listener,
            None,
            Arc::new(Stopwatch::new(false)),
            Some(Arc::downgrade(&dispatcher)),
            None,
        );

        assert_eq!(expected, wrapped_listener.get_info("foo").callable);
    }
}

#[test]
fn testStubIsBuiltOnFirstUse() {
    let wrapped_listener = WrappedListener::new(
        Listener::Lazy(Factory::named(FOO_LISTENER, foo), "listen"),
        None,
        Arc::new(Stopwatch::new(false)),
        None,
        None,
    );

    let info = wrapped_listener.get_info("foo");
    assert_eq!(format!("{FOO_LISTENER}::listen()"), info.stub);
    assert_eq!(Some(format!("{FOO_LISTENER}::listen")), info.callable);
}

#[test]
fn testStopwatchEventIsStoppedWhenListenerThrows() {
    let stopwatch = Arc::new(Stopwatch::new(false));
    let dispatcher = EventDispatcher::new();

    let wrapped_listener = WrappedListener::new(
        Listener::closure(|_, _, _| Err("exception".into())),
        None,
        stopwatch.clone(),
        None,
        None,
    );

    let result = wrapped_listener.call("__invoke", &mut Event::new(), "foo", &dispatcher);
    assert!(result.is_err());
    // The listener's Stopwatch event (named "closure") was started and stopped.
    let event = stopwatch.get_event("closure");
    assert!(
        event
            .as_ref()
            .is_ok_and(|e| !e.is_started() && e.get_periods().len() == 1)
    );
}
