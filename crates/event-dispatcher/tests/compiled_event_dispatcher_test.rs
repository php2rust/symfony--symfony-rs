//! CompiledEventDispatcherTest.php at symfony/event-dispatcher v8.2.2.
//! Names and assertions are PHPUnit's. The locator's objects are
//! `Recorded`; PHP's `\WeakReference` is a [`Weak`].
//!
//! Upstream: symfony/event-dispatcher Tests/CompiledEventDispatcherTest.php

use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_rustfony_event_dispatcher::{
    Callable, CompiledEventDispatcher, ContractsEventDispatcherInterface, Event, EventDispatcher,
    EventDispatcherInterface, EventObject, EventSubscriber, Listener,
    ListenerIntrospectionInterface, ListenerMap, LogicException, ScopedEventDispatcher,
    Subscription, Throwable, UndefinedMethod,
};

const PRE_FOO: &str = "pre.foo";
const POST_FOO: &str = "post.foo";

type TestResult = Result<(), Throwable>;
type Log = Arc<Mutex<Vec<String>>>;
type Listeners<'a> = &'a [(&'a str, &'a [(i64, &'a [(&'a str, &'static str)])])];

fn push(log: &Log, line: &str) {
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(line.to_owned());
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap_or_else(PoisonError::into_inner))
}

/// An object of the locator: `onEvent()` and `stopPropagation()` log its id.
struct Recorded {
    id: String,
    called: Log,
}

impl Callable for Recorded {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _: &str,
        _: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onEvent" => push(&self.called, &self.id),
            "stopPropagation" => {
                push(&self.called, &self.id);
                let event = event.downcast_mut::<Event>().ok_or("not an Event")?;
                event.stop_propagation();
            }
            _ => return Err(UndefinedMethod::error(self.class(), method)),
        }
        Ok(())
    }
}

/// The dispatcher, the ids of the called listeners and of the fetched ones.
fn create_dispatcher(listeners: Listeners<'_>) -> (Arc<CompiledEventDispatcher>, Log, Log) {
    let (called, fetched) = (Log::default(), Log::default());
    let listeners = listeners
        .iter()
        .map(|(event, by_priority)| {
            let by_priority = by_priority
                .iter()
                .map(|(priority, services)| {
                    let services = services
                        .iter()
                        .map(|&(id, method)| (id.to_owned(), method))
                        .collect();
                    (*priority, services)
                })
                .collect();
            ((*event).to_owned(), by_priority)
        })
        .collect();
    let locator = {
        let (called, fetched) = (called.clone(), fetched.clone());
        move |id: &str| {
            push(&fetched, id);
            Arc::new(Recorded {
                id: id.to_owned(),
                called: called.clone(),
            }) as Arc<dyn Callable>
        }
    };
    let map = ListenerMap::from_services(listeners, locator);
    (
        Arc::new(CompiledEventDispatcher::from(map)),
        called,
        fetched,
    )
}

#[test]
fn testListenersRunInTheOrderOfTheMap() -> TestResult {
    let (dispatcher, called, _) = create_dispatcher(&[(
        PRE_FOO,
        &[
            (10, &[("high", "onEvent")]),
            (0, &[("first", "onEvent"), ("second", "onEvent")]),
        ],
    )]);

    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["high", "first", "second"], take(&called));
    Ok(())
}

#[test]
fn testAnEventWithoutListenersDispatches() -> TestResult {
    let (dispatcher, called, _) = create_dispatcher(&[(PRE_FOO, &[(0, &[("foo", "onEvent")])])]);

    // PHP returns the event; here the caller keeps it.
    dispatcher.dispatch(&mut Event::new(), Some(POST_FOO))?;

    assert_eq!(take(&called), [] as [std::string::String; 0]);
    Ok(())
}

#[test]
fn testAListenerIsFetchedWhenItIsAboutToRun() -> TestResult {
    let (dispatcher, called, fetched) = create_dispatcher(&[
        (
            PRE_FOO,
            &[(0, &[("first", "stopPropagation"), ("second", "onEvent")])],
        ),
        (POST_FOO, &[(0, &[("third", "onEvent")])]),
    ]);

    assert_eq!(take(&fetched), [] as [std::string::String; 0]);

    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(
        vec!["first"],
        take(&fetched),
        "the listener that propagation never reached is not fetched, and neither is the one of another event"
    );
    assert_eq!(vec!["first"], take(&called));
    Ok(())
}

#[test]
fn testHasListenersDoesNotFetchAnything() {
    let (dispatcher, _, fetched) = create_dispatcher(&[(PRE_FOO, &[(0, &[("foo", "onEvent")])])]);

    assert!(dispatcher.has_listeners(None));
    assert!(dispatcher.has_listeners(Some(PRE_FOO)));
    assert!(!dispatcher.has_listeners(Some(POST_FOO)));
    assert_eq!(take(&fetched), [] as [std::string::String; 0]);
}

#[test]
fn testShutdownReleasesTheListeners() -> TestResult {
    let (dispatcher, called, fetched) =
        create_dispatcher(&[(PRE_FOO, &[(0, &[("foo", "onEvent")])])]);

    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;
    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["foo"], take(&fetched));

    dispatcher.shutdown();
    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["foo"], take(&fetched));
    assert_eq!(vec!["foo", "foo", "foo"], take(&called));
    Ok(())
}

#[test]
fn testShutdownReleasesTheListenersOfAThawedDispatcher() -> TestResult {
    let (dispatcher, called, _) = create_dispatcher(&[(PRE_FOO, &[(0, &[("foo", "onEvent")])])]);
    let listener: Weak<dyn Callable> = dispatcher.get_listeners(PRE_FOO)[0]
        .object()
        .map(Arc::downgrade)
        .ok_or("no object")?;

    assert!(listener.upgrade().is_some());

    dispatcher.shutdown();

    assert!(listener.upgrade().is_none());

    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["foo"], take(&called));
    Ok(())
}

#[test]
fn testAddingAListenerKeepsTheCompiledOnes() -> TestResult {
    let (dispatcher, called, _) =
        create_dispatcher(&[(PRE_FOO, &[(0, &[("compiled", "onEvent")])])]);

    let log = called.clone();
    dispatcher.add_listener(
        PRE_FOO,
        Listener::closure(move |_, _, _| {
            push(&log, "added");
            Ok(())
        }),
        -10,
    )?;
    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["compiled", "added"], take(&called));
    Ok(())
}

#[test]
fn testRemovingACompiledListener() -> TestResult {
    let (dispatcher, called, _) =
        create_dispatcher(&[(PRE_FOO, &[(0, &[("foo", "onEvent"), ("bar", "onEvent")])])]);

    let listeners = dispatcher.get_listeners(PRE_FOO);

    assert_eq!(2, listeners.len());
    assert_eq!(
        Some(0),
        dispatcher.get_listener_priority(PRE_FOO, &listeners[0])
    );

    dispatcher.remove_listener(PRE_FOO, &listeners[0])?;
    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["bar"], take(&called));
    Ok(())
}

#[test]
fn testRemovingACompiledListenerThroughAScopedDispatcher() -> TestResult {
    let (dispatcher, called, _) =
        create_dispatcher(&[(PRE_FOO, &[(0, &[("foo", "onEvent"), ("bar", "onEvent")])])]);
    let scoped = ScopedEventDispatcher::new(dispatcher.clone());

    scoped.remove_listener(PRE_FOO, &dispatcher.get_listeners(PRE_FOO)[0])?;
    scoped.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["bar"], take(&called));

    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["foo", "bar"], take(&called));
    Ok(())
}

struct Subscriber(Log);

impl Callable for Subscriber {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn call(
        &self,
        method: &str,
        _: &mut dyn EventObject,
        _: &str,
        _: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if method != "onPreFoo" {
            return Err(UndefinedMethod::error(self.class(), method));
        }
        push(&self.0, "subscriber");
        Ok(())
    }
}

impl EventSubscriber for Subscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(PRE_FOO, Subscription::Prioritized("onPreFoo", 100))]
    }
}

#[test]
fn testSubscribersRunNextToTheCompiledListeners() -> TestResult {
    let (dispatcher, called, _) =
        create_dispatcher(&[(PRE_FOO, &[(0, &[("compiled", "onEvent")])])]);
    let subscriber: Arc<dyn EventSubscriber> = Arc::new(Subscriber(called.clone()));

    dispatcher.add_subscriber(subscriber.clone())?;
    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["subscriber", "compiled"], take(&called));

    dispatcher.remove_subscriber(&subscriber)?;
    dispatcher.dispatch(&mut Event::new(), Some(PRE_FOO))?;

    assert_eq!(vec!["compiled"], take(&called));
    Ok(())
}

struct NoEvents;

impl Callable for NoEvents {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn call(
        &self,
        method: &str,
        _: &mut dyn EventObject,
        _: &str,
        _: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        Err(UndefinedMethod::error(self.class(), method))
    }
}

impl EventSubscriber for NoEvents {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Vec::new()
    }
}

#[test]
fn testMutatingTheDispatcherIsDeprecated() -> TestResult {
    type Mutation = fn(
        &CompiledEventDispatcher,
        &Listener,
        &Arc<dyn EventSubscriber>,
    ) -> Result<(), LogicException>;

    let (dispatcher, _, _) = create_dispatcher(&[]);
    let listener = Listener::closure(|_, _, _| Ok(()));
    let subscriber: Arc<dyn EventSubscriber> = Arc::new(NoEvents);
    let mutations: [(&str, Mutation); 4] = [
        ("addListener", |d, l, _| {
            d.add_listener(PRE_FOO, l.clone(), 0)
        }),
        ("addSubscriber", |d, _, s| d.add_subscriber(s.clone())),
        ("removeListener", |d, l, _| d.remove_listener(PRE_FOO, l)),
        ("removeSubscriber", |d, _, s| d.remove_subscriber(s)),
    ];

    for (method, mutate) in mutations {
        let deprecations = Log::default();
        let sink = deprecations.clone();
        symfony_deprecation_contracts::with_handler(
            move |d| push(&sink, &String::from_utf8_lossy(&d.message)),
            || mutate(&dispatcher, &listener, &subscriber),
        )?;

        let deprecations = take(&deprecations);
        assert_eq!(1, deprecations.len());
        assert!(
            deprecations[0].starts_with(&format!(
                "Since symfony/event-dispatcher 8.2: Calling \"{}::{method}()\" is deprecated, ",
                CompiledEventDispatcher::CLASS
            )),
            "{}",
            deprecations[0]
        );
        assert!(
            deprecations[0].ends_with(
                "a \"Symfony\\Component\\EventDispatcher\\ScopedEventDispatcher\" wrapping this one instead."
            ),
            "{}",
            deprecations[0]
        );
    }
    Ok(())
}

/// Not in PHP's tests: the plain dispatcher is not deprecated.
#[test]
fn a_plain_dispatcher_triggers_no_deprecation() -> TestResult {
    let deprecations = Log::default();
    let sink = deprecations.clone();
    symfony_deprecation_contracts::with_handler(
        move |d| push(&sink, &String::from_utf8_lossy(&d.message)),
        || EventDispatcher::new().add_listener(PRE_FOO, Listener::closure(|_, _, _| Ok(())), 0),
    )?;
    assert_eq!(take(&deprecations), [] as [std::string::String; 0]);
    Ok(())
}
