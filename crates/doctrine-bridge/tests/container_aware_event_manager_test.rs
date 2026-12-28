//! Port of Symfony\Bridge\Doctrine\Tests\ContainerAwareEventManagerTest.
//!
//! The DI `Container` is a map of listener services behind a
//! [`ListenerLocator`]; `MyListener` and `MySubscriber` count their calls
//! as upstream's fixtures do. `assertSame()` on listener lists compares
//! the objects' identities.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Tests/ContainerAwareEventManagerTest.php

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_rustfony_doctrine_bridge::container_aware_event_manager::{
    ContainerAwareEventManager, InitialListener, ListenerLocator, ListenerRef,
};
use php2rust_doctrine_event_manager::{
    EventArgs, EventListener, EventManagerInterface, EventSubscriber, ListenerError, ListenerId,
    Listeners, undefined_method,
};
use rstest::{fixture, rstest};

/// `class MyListener`.
#[derive(Debug, Default)]
struct MyListener {
    called_by_invoke_count: AtomicI64,
    called_by_event_name_count: AtomicI64,
    /// `MySubscriber`'s `$listenedEvents`, `None` for a `MyListener`.
    listened_events: Option<Vec<String>>,
}

impl MyListener {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn invoke_count(&self) -> i64 {
        self.called_by_invoke_count.load(Ordering::SeqCst)
    }

    fn event_name_count(&self) -> i64 {
        self.called_by_event_name_count.load(Ordering::SeqCst)
    }
}

impl EventListener for MyListener {
    fn call(&self, event_name: &str, _event_args: &dyn EventArgs) -> Result<(), ListenerError> {
        match event_name {
            "__invoke" => self.called_by_invoke_count.fetch_add(1, Ordering::SeqCst),
            "foo" => self
                .called_by_event_name_count
                .fetch_add(1, Ordering::SeqCst),
            _ => return Err(undefined_method(self.class(), event_name)),
        };
        Ok(())
    }

    fn class(&self) -> &str {
        if self.listened_events.is_some() {
            "Symfony\\Bridge\\Doctrine\\Tests\\MySubscriber"
        } else {
            "Symfony\\Bridge\\Doctrine\\Tests\\MyListener"
        }
    }

    fn is_invokable(&self) -> bool {
        true
    }
}

impl EventSubscriber for MyListener {
    fn get_subscribed_events(&self) -> Vec<String> {
        self.listened_events.clone().unwrap_or_default()
    }
}

/// `new MySubscriber($listenedEvents)`.
fn my_subscriber(listened_events: &[&str]) -> Arc<MyListener> {
    Arc::new(MyListener {
        listened_events: Some(listened_events.iter().map(|e| (*e).to_owned()).collect()),
        ..MyListener::default()
    })
}

/// The test's `Container`: `set()` and `get()` of listener services.
#[derive(Clone, Default)]
struct Container(Arc<Mutex<HashMap<String, Arc<dyn EventListener>>>>);

impl Container {
    fn set(&self, id: &str, listener: Arc<dyn EventListener>) {
        self.0.lock().unwrap().insert(id.to_owned(), listener);
    }

    fn locator(&self) -> ListenerLocator {
        let services = self.0.clone();
        Arc::new(
            move |id: &str| -> Result<Arc<dyn EventListener>, ListenerError> {
                services.lock().unwrap().get(id).cloned().ok_or_else(|| {
                    format!("You have requested a non-existent service \"{id}\".").into()
                })
            },
        )
    }
}

/// `setUp()`: the container and the event manager.
struct Fixture {
    container: Container,
    evm: ContainerAwareEventManager,
}

#[fixture]
fn set_up() -> Fixture {
    let container = Container::default();
    let evm = ContainerAwareEventManager::new(container.locator(), Vec::new());
    Fixture { container, evm }
}

/// `array_values($listeners)` as listener ids.
fn ids(listeners: &Listeners) -> Vec<ListenerId> {
    listeners.iter().map(|(_, l)| ListenerId::of(l)).collect()
}

/// The ids of `listeners`.
fn expected(listeners: &[&Arc<MyListener>]) -> Vec<ListenerId> {
    listeners
        .iter()
        .map(|l| {
            let l: Arc<dyn EventListener> = (*l).clone();
            ListenerId::of(&l)
        })
        .collect()
}

fn object(listener: &Arc<MyListener>) -> ListenerRef {
    ListenerRef::Object(listener.clone())
}

fn service(id: &str) -> ListenerRef {
    ListenerRef::Service(id.to_owned())
}

#[rstest]
fn testDispatchEventRespectOrder(set_up: Fixture) {
    let Fixture { container, .. } = set_up;
    let evm = ContainerAwareEventManager::new(
        container.locator(),
        vec![
            InitialListener::Listener(vec!["foo".to_owned()], service("list1")),
            InitialListener::Listener(vec!["foo".to_owned()], service("list2")),
        ],
    );

    let listener1 = MyListener::new();
    container.set("list1", listener1.clone());
    let listener2 = MyListener::new();
    container.set("list2", listener2.clone());

    assert_eq!(
        expected(&[&listener1, &listener2]),
        ids(&evm.try_get_listeners("foo").unwrap())
    );
}

#[rstest]
fn testUsingDoctrineSubscribersThrows(set_up: Fixture) {
    let subscriber = my_subscriber(&["foo"]);
    let evm = ContainerAwareEventManager::new(
        set_up.container.locator(),
        vec![InitialListener::Other(subscriber.class().to_owned())],
    );

    let Err(error) = evm.try_get_listeners("foo") else {
        panic!("no exception");
    };
    let thrown = error
        .downcast_ref::<php2rs_compatibility_tools::value::Thrown>()
        .unwrap();
    assert_eq!("InvalidArgumentException", thrown.class);
    assert_eq!(
        "Using Doctrine subscriber \"Symfony\\Bridge\\Doctrine\\Tests\\MySubscriber\" is not allowed. Register it as a listener instead, using e.g. the #[AsDoctrineListener] or #[AsDocumentListener] attribute.",
        thrown.message.to_string_lossy()
    );
}

/// The listeners of `testDispatchEvent()` and
/// `testAddEventListenerAfterDispatchEvent()`, added and dispatched once.
fn add_and_dispatch(set_up: &Fixture, lazy: [&str; 3]) -> [Arc<MyListener>; 5] {
    let Fixture { container, evm } = set_up;
    let listener1 = MyListener::new();
    container.set(lazy[0], listener1.clone());
    evm.try_add_event_listener(&["foo"], &service(lazy[0]))
        .unwrap();
    let listener2 = MyListener::new();
    evm.try_add_event_listener(&["foo"], &object(&listener2))
        .unwrap();
    let listener3 = MyListener::new();
    container.set(lazy[1], listener3.clone());
    evm.try_add_event_listener(&["bar"], &service(lazy[1]))
        .unwrap();
    let listener4 = MyListener::new();
    evm.try_add_event_listener(&["bar"], &object(&listener4))
        .unwrap();
    container.set(lazy[2], MyListener::new());
    let listener5 = MyListener::new();
    evm.try_add_event_listener(&["foo"], &object(&listener5))
        .unwrap();
    evm.try_add_event_listener(&["bar"], &object(&listener5))
        .unwrap();

    evm.try_dispatch_event("foo", None).unwrap();
    evm.try_dispatch_event("bar", None).unwrap();

    [listener1, listener2, listener3, listener4, listener5]
}

#[rstest]
fn testDispatchEvent(set_up: Fixture) {
    let [listener1, listener2, listener3, listener4, listener5] =
        add_and_dispatch(&set_up, ["lazy1", "lazy2", "lazy3"]);

    assert_eq!(
        [(0, 1), (0, 1), (1, 0), (1, 0), (1, 1)],
        [&listener1, &listener2, &listener3, &listener4, &listener5]
            .map(|l| (l.invoke_count(), l.event_name_count()))
    );
}

#[rstest]
fn testAddEventListenerAfterDispatchEvent(set_up: Fixture) {
    let [listener1, listener2, listener3, listener4, listener5] =
        add_and_dispatch(&set_up, ["lazy1", "lazy2", "lazy3"]);
    let [listener6, listener7, listener8, listener9, listener10] =
        add_and_dispatch(&set_up, ["lazy4", "lazy5", "lazy6"]);

    assert_eq!(
        [
            (0, 2),
            (0, 2),
            (2, 0),
            (2, 0),
            (2, 2),
            (0, 1),
            (0, 1),
            (1, 0),
            (1, 0),
            (1, 1)
        ],
        [
            &listener1,
            &listener2,
            &listener3,
            &listener4,
            &listener5,
            &listener6,
            &listener7,
            &listener8,
            &listener9,
            &listener10
        ]
        .map(|l| (l.invoke_count(), l.event_name_count()))
    );
}

#[rstest]
fn testGetListenersForEvent(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    let listener1 = MyListener::new();
    container.set("lazy", listener1.clone());
    evm.try_add_event_listener(&["foo"], &service("lazy"))
        .unwrap();
    let listener2 = MyListener::new();
    evm.try_add_event_listener(&["foo"], &object(&listener2))
        .unwrap();

    assert_eq!(
        expected(&[&listener1, &listener2]),
        ids(&evm.try_get_listeners("foo").unwrap())
    );
}

#[rstest]
fn testGetAllListeners(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    let listener1 = MyListener::new();
    container.set("lazy", listener1.clone());
    evm.try_add_event_listener(&["foo"], &service("lazy"))
        .unwrap();
    let listener2 = MyListener::new();
    evm.try_add_event_listener(&["foo"], &object(&listener2))
        .unwrap();

    let all = evm.try_get_all_listeners().unwrap();
    let foo = &all.iter().find(|(event, _)| event == "foo").unwrap().1;
    assert_eq!(expected(&[&listener1, &listener2]), ids(foo));
}

#[test]
fn testGetListenersWhenALazyListenerAddsListeners() {
    let listener1 = MyListener::new();
    let listener2 = MyListener::new();
    let listener3 = MyListener::new();
    let evm_slot: Arc<OnceLock<Weak<ContainerAwareEventManager>>> = Arc::new(OnceLock::new());
    let container: ListenerLocator = {
        let evm_slot = evm_slot.clone();
        let listener2 = listener2.clone();
        let listener3 = listener3.clone();
        Arc::new(
            move |id: &str| -> Result<Arc<dyn EventListener>, ListenerError> {
                assert_eq!("lazy2", id);
                let evm = evm_slot.get().and_then(Weak::upgrade).unwrap();
                evm.try_add_event_listener(&["foo"], &object(&listener3))?;

                Ok(listener2.clone())
            },
        )
    };
    let evm = Arc::new(ContainerAwareEventManager::new(container, Vec::new()));
    evm_slot.set(Arc::downgrade(&evm)).unwrap();

    evm.try_add_event_listener(&["foo"], &object(&listener1))
        .unwrap();
    evm.try_add_event_listener(&["foo"], &service("lazy2"))
        .unwrap();

    let expected = expected(&[&listener1, &listener2, &listener3]);

    assert_eq!(expected, ids(&evm.try_get_listeners("foo").unwrap()));
    assert_eq!(expected, ids(&evm.try_get_listeners("foo").unwrap()));
}

#[rstest]
fn testRemoveEventListener(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    let listener1 = MyListener::new();
    container.set("lazy", listener1.clone());
    evm.try_add_event_listener(&["foo"], &service("lazy"))
        .unwrap();
    let listener2 = MyListener::new();
    evm.try_add_event_listener(&["foo"], &object(&listener2))
        .unwrap();

    evm.try_remove_event_listener(&["foo"], &object(&listener2))
        .unwrap();
    assert_eq!(
        expected(&[&listener1]),
        ids(&evm.try_get_listeners("foo").unwrap())
    );

    evm.try_remove_event_listener(&["foo"], &service("lazy"))
        .unwrap();
    assert!(evm.try_get_listeners("foo").unwrap().is_empty());
}

#[rstest]
fn testRemoveLazyEventListenerByObject(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    let listener1 = MyListener::new();
    container.set("lazy1", listener1.clone());
    let listener2 = MyListener::new();
    container.set("lazy2", listener2.clone());
    evm.try_add_event_listener(&["foo"], &service("lazy1"))
        .unwrap();
    evm.try_add_event_listener(&["foo"], &service("lazy2"))
        .unwrap();

    evm.try_remove_event_listener(&["foo"], &object(&listener1))
        .unwrap();
    assert_eq!(
        expected(&[&listener2]),
        ids(&evm.try_get_listeners("foo").unwrap())
    );

    evm.try_remove_event_listener(&["foo"], &object(&listener2))
        .unwrap();
    assert!(evm.try_get_listeners("foo").unwrap().is_empty());
}

#[test]
fn testRemoveLazyEventListenerByObjectKeepsListenersLazy() {
    let called = Arc::new(AtomicI64::new(0));
    let listener = MyListener::new();
    let locator: ListenerLocator = {
        let (called, listener) = (Arc::clone(&called), Arc::clone(&listener));
        Arc::new(
            move |id: &str| -> Result<Arc<dyn EventListener>, ListenerError> {
                called.fetch_add(1, Ordering::SeqCst);
                Ok(if id == "lazy1" {
                    listener.clone()
                } else {
                    MyListener::new()
                })
            },
        )
    };
    let evm = ContainerAwareEventManager::new(locator, Vec::new());
    evm.try_add_event_listener(&["foo"], &service("lazy1"))
        .unwrap();
    evm.try_add_event_listener(&["foo"], &service("lazy2"))
        .unwrap();

    evm.try_remove_event_listener(&["foo"], &object(&listener))
        .unwrap();
    assert_eq!(0, called.load(Ordering::SeqCst));

    assert_eq!(1, evm.try_get_listeners("foo").unwrap().len());
}

#[rstest]
fn testDispatchEventAfterRemovingLazyEventListenerByObject(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    let listener = MyListener::new();
    container.set("lazy", listener.clone());
    evm.try_add_event_listener(&["foo"], &service("lazy"))
        .unwrap();

    evm.try_remove_event_listener(&["foo"], &object(&listener))
        .unwrap();
    evm.try_dispatch_event("foo", None).unwrap();

    assert_eq!(0, listener.event_name_count());
}

#[rstest]
fn testRemoveLazyEventSubscriberByObject(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    let subscriber = my_subscriber(&["foo"]);
    container.set("lazy", subscriber.clone());
    evm.try_add_event_listener(&["foo"], &service("lazy"))
        .unwrap();

    let subscriber: Arc<dyn EventSubscriber> = subscriber;
    evm.try_remove_event_subscriber(&subscriber).unwrap();

    assert!(evm.try_get_listeners("foo").unwrap().is_empty());
}

#[rstest]
fn testRemoveEventListenerOnSeveralEvents(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    container.set("lazy", MyListener::new());
    evm.try_add_event_listener(&["foo", "bar"], &service("lazy"))
        .unwrap();

    evm.try_get_listeners("foo").unwrap();
    evm.try_remove_event_listener(&["foo", "bar"], &service("lazy"))
        .unwrap();

    assert!(evm.try_get_listeners("foo").unwrap().is_empty());
    assert!(evm.try_get_listeners("bar").unwrap().is_empty());
}

#[rstest]
fn testRemoveAllEventListener(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    container.set("lazy", MyListener::new());
    evm.try_add_event_listener(&["foo"], &service("lazy"))
        .unwrap();
    evm.try_add_event_listener(&["foo"], &object(&MyListener::new()))
        .unwrap();

    for (event, listeners) in evm.try_get_all_listeners().unwrap() {
        for (_, listener) in listeners {
            evm.try_remove_event_listener(&[event.as_str()], &ListenerRef::Object(listener))
                .unwrap();
        }
    }

    assert!(evm.try_get_listeners("foo").unwrap().is_empty());
}

#[rstest]
fn testRemoveEventListenerAfterDispatchEvent(set_up: Fixture) {
    let Fixture { container, evm } = set_up;
    let listener1 = MyListener::new();
    container.set("lazy", listener1.clone());
    evm.try_add_event_listener(&["foo"], &service("lazy"))
        .unwrap();
    let listener2 = MyListener::new();
    evm.try_add_event_listener(&["foo"], &object(&listener2))
        .unwrap();

    evm.try_dispatch_event("foo", None).unwrap();

    evm.try_remove_event_listener(&["foo"], &object(&listener2))
        .unwrap();
    assert_eq!(
        expected(&[&listener1]),
        ids(&evm.try_get_listeners("foo").unwrap())
    );

    evm.try_remove_event_listener(&["foo"], &service("lazy"))
        .unwrap();
    assert!(evm.try_get_listeners("foo").unwrap().is_empty());
}

/// The ORM asks `hasListeners()` before it dispatches: the exception of a
/// Doctrine subscriber reaches the caller of the dispatch, once.
#[test]
fn an_error_of_has_listeners_is_thrown_by_the_dispatch() {
    let manager: Arc<dyn EventManagerInterface> = Arc::new(ContainerAwareEventManager::new(
        Container::default().locator(),
        vec![InitialListener::Other("App\\Subscriber".to_owned())],
    ));

    assert!(manager.has_listeners("foo"));
    let error = manager.dispatch_event("foo", None).unwrap_err();
    let error = error.downcast_ref::<Thrown>().unwrap();
    assert_eq!("InvalidArgumentException", error.class);

    assert!(!manager.has_listeners("foo"));
    manager.dispatch_event("foo", None).unwrap();
}

#[rstest]
fn testDispatchEventAfterALazyListenerFailedToInitialize() {
    let [listener1, listener2, listener3] = [(); 3].map(|()| MyListener::new());
    let fail = Arc::new(AtomicBool::new(true));
    let locator: ListenerLocator = {
        let fail = Arc::clone(&fail);
        let listeners = [&listener1, &listener2, &listener3].map(Arc::clone);
        Arc::new(move |id: &str| {
            let [listener1, listener2, listener3] = &listeners;
            Ok(match id {
                "lazy1" => listener1.clone(),
                "lazy2" if fail.load(Ordering::SeqCst) => {
                    return Err("Cannot build lazy2.".into());
                }
                "lazy2" => listener2.clone(),
                _ => listener3.clone(),
            })
        })
    };
    let evm = ContainerAwareEventManager::new(locator, Vec::new());
    for id in ["lazy1", "lazy2", "lazy3"] {
        evm.try_add_event_listener(&["foo"], &service(id)).unwrap();
    }

    let error = evm.try_dispatch_event("foo", None).unwrap_err();
    assert_eq!("Cannot build lazy2.", error.to_string());

    fail.store(false, Ordering::SeqCst);
    evm.try_dispatch_event("foo", None).unwrap();

    assert_eq!(
        expected(&[&listener1, &listener2, &listener3]),
        ids(&evm.try_get_listeners("foo").unwrap())
    );
    assert_eq!(1, listener1.event_name_count());
    assert_eq!(1, listener2.event_name_count());
    assert_eq!(1, listener3.event_name_count());
}
