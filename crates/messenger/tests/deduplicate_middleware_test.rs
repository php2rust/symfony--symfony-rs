//! Upstream: symfony/messenger Tests/Middleware/DeduplicateMiddlewareTest.php
//!
//! `createMock(LockFactory::class)` is a real `LockFactory` over a mocked
//! store here: the middleware makes no lock it does not use, so a store
//! that sees no call is a factory that made no lock.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::exception::{ExceptionClass, MessengerException, Throwable, thrown};
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::middleware::{
    DeduplicateMiddleware, HandleMessageMiddleware, Middleware, MiddlewareInterface,
    SendMessageMiddleware, StackInterface, StackMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    DeduplicateStamp, HandledStamp, ReceivedStamp, RedispatchStamp, Stamp, TrustStamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use php2rs_rustfony_messenger::{Envelope, MessageBus, MessageBusInterface};
use rstest::rstest;
use symfony_lock::exception::Result as LockResult;
use symfony_lock::persisting_store_interface::PersistingStoreInterface;
use symfony_lock::store::{FlockStore, InMemoryStore, SemaphoreStore};
use symfony_lock::{Exception as LockException, Key, LockFactory, LockInterface as _, Store};

use crate::support::{CallbackMiddleware, DUMMY_MESSAGE, dummy_message, get_stack_mock};

/// Calls of a [`MockStore`] method, and what it does.
type Answer = Box<dyn Fn() -> LockResult<bool> + Send + Sync>;

/// `createMock(PersistingStoreInterface::class)`: counts its calls; each
/// method answers with its handler (`Ok(false)` by default).
#[derive(Default)]
pub(crate) struct MockStore {
    calls: Mutex<Vec<&'static str>>,
    answers: Mutex<Vec<(&'static str, Answer)>>,
}

impl std::fmt::Debug for MockStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MockStore").finish_non_exhaustive()
    }
}

impl MockStore {
    pub(crate) fn on(
        self,
        method: &'static str,
        answer: impl Fn() -> LockResult<bool> + Send + Sync + 'static,
    ) -> Self {
        self.answers
            .lock()
            .unwrap()
            .push((method, Box::new(answer)));
        self
    }

    pub(crate) fn count(&self, method: &str) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|m| **m == method)
            .count()
    }

    pub(crate) fn total(&self) -> usize {
        self.calls.lock().unwrap().len()
    }

    fn call(&self, method: &'static str) -> LockResult<bool> {
        self.calls.lock().unwrap().push(method);
        let answers = self.answers.lock().unwrap();
        answers
            .iter()
            .find(|(m, _)| *m == method)
            .map_or(Ok(false), |(_, answer)| answer())
    }
}

impl PersistingStoreInterface for MockStore {
    fn save(&self, _key: &Key) -> LockResult<()> {
        self.call("save").map(drop)
    }

    fn delete(&self, _key: &Key) -> LockResult<()> {
        self.call("delete").map(drop)
    }

    fn exists(&self, _key: &Key) -> LockResult<bool> {
        self.call("exists")
    }

    fn put_off_expiration(&self, _key: &Key, _ttl: f64) -> LockResult<()> {
        self.call("putOffExpiration").map(drop)
    }
}

/// `SemaphoreStore::isSupported() ? new SemaphoreStore() : new FlockStore()`.
fn store() -> Store {
    if SemaphoreStore::is_supported() {
        // `is_supported()` is false: see symfony-lock's README.
        unreachable!("System V semaphores are not ported");
    }
    Arc::new(FlockStore::new(None).unwrap())
}

/// The tests that lock the resource `id` in the shared temporary
/// directory run one at a time, as PHPUnit runs them.
fn serialized() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `MiddlewareTestCase::getThrowingStackMock($throwable)`: the next
/// middleware throws `throwable` (a `RuntimeException('Thrown from next
/// middleware.')` by default), once.
fn get_throwing_stack_mock(
    throwable: Option<Throwable>,
) -> (Box<dyn StackInterface>, Arc<CallbackMiddleware>) {
    let throwable =
        throwable.unwrap_or_else(|| thrown("RuntimeException", "Thrown from next middleware."));
    let next = CallbackMiddleware::new(move |_, _| Err(Arc::clone(&throwable)));
    (
        Box::new(StackMiddleware::of(Arc::clone(&next) as Middleware)),
        next,
    )
}

fn handle(
    decorator: &dyn MiddlewareInterface,
    envelope: Envelope,
    next_is_called: bool,
) -> Envelope {
    let (stack, next) = get_stack_mock(next_is_called);
    let envelope = decorator.handle(envelope, &*stack).unwrap();
    if let Some(next) = next {
        assert_eq!(
            1,
            next.calls.load(std::sync::atomic::Ordering::SeqCst),
            "the next middleware must be called once"
        );
    }
    envelope
}

fn dedup_envelope() -> Envelope {
    Envelope::new(
        dummy_message("Hello"),
        vec![Arc::new(DeduplicateStamp::new("id")) as Stamp],
    )
}

fn received() -> Stamp {
    Arc::new(ReceivedStamp::new("transport"))
}

#[test]
fn testDeduplicateMiddlewareIgnoreIfMessageIsNotLockable() {
    let message = dummy_message("Hello");
    let envelope = Envelope::new(message, vec![]);

    let store = Arc::new(MockStore::default());
    let decorator = php2rs_rustfony_messenger::middleware::DeduplicateMiddleware::new(
        LockFactory::new(Arc::clone(&store) as Store),
    );

    handle(&decorator, envelope, true);
    assert_eq!(0, store.total());
}

#[test]
fn testDeduplicateMiddlewareIfMessageHasKey() {
    let _serialized = serialized();
    let envelope = dedup_envelope();

    let decorator = php2rs_rustfony_messenger::middleware::DeduplicateMiddleware::new(
        LockFactory::new(store()),
    );

    let envelope = handle(&decorator, envelope, true);
    assert!(envelope.last(DeduplicateStamp::CLASS).is_some());

    let envelope2 = dedup_envelope();
    handle(&decorator, envelope2, false);

    // Simulate receiving the first message.
    let envelope = envelope.with([received()]);
    handle(&decorator, envelope, true);

    let envelope3 = dedup_envelope();
    handle(&decorator, envelope3, true);
}

#[test]
fn testDeduplicateMiddlewareIfTheSameEnvelopeIsDispatchedTwice() {
    let _serialized = serialized();
    let decorator = php2rs_rustfony_messenger::middleware::DeduplicateMiddleware::new(
        LockFactory::new(store()),
    );
    let envelope = dedup_envelope();

    let sent = handle(&decorator, envelope.clone(), true);
    handle(&decorator, envelope, false);

    handle(&decorator, sent.with([received()]), true);
}

#[test]
fn testLockIsNotReleasedWhenHandlerThrows() {
    let _serialized = serialized();
    let decorator = php2rs_rustfony_messenger::middleware::DeduplicateMiddleware::new(
        LockFactory::new(store()),
    );

    // Enqueue step: acquires the lock.
    let enqueue = dedup_envelope();
    let enqueue = handle(&decorator, enqueue, true);

    // Consumer step: the handler throws; the lock must NOT be released so the
    // failed message keeps its deduplication guarantee while waiting for retry.
    let consumed = enqueue.with([received()]);

    let (stack, next) = get_throwing_stack_mock(None);
    let e = decorator
        .handle(consumed.clone(), &*stack)
        .expect_err("The handler exception must propagate.");
    assert!(e.is_a("RuntimeException"));
    assert_eq!(
        "Thrown from next middleware.",
        e.message().to_string_lossy()
    );
    assert_eq!(1, next.calls());

    // A new enqueue with the same key must be swallowed (lock still held).
    let duplicate = dedup_envelope();
    handle(&decorator, duplicate, false);

    // Release the lock so the test leaves no stale state for re-runs.
    handle(&decorator, consumed, true);
}

#[test]
fn testLockIsReleasedWhenTheMessageCannotBeSent() {
    let _serialized = serialized();
    let decorator = php2rs_rustfony_messenger::middleware::DeduplicateMiddleware::new(
        LockFactory::new(store()),
    );

    let failed = dedup_envelope();

    let exception: Throwable =
        MessengerException::new(ExceptionClass::Transport, "Could not connect.").into();
    let (stack, _next) = get_throwing_stack_mock(Some(Arc::clone(&exception)));
    let e = decorator
        .handle(failed, &*stack)
        .expect_err("The send exception must propagate.");
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));
    assert!(Arc::ptr_eq(&exception, &e));

    let retry = dedup_envelope();
    let retry = handle(&decorator, retry, true);

    handle(&decorator, retry.with([received()]), true);
}

#[test]
fn testSendExceptionIsKeptWhenTheLockCannotBeReleased() {
    let store = Arc::new(
        MockStore::default().on("exists", || Err(LockException::runtime("Store is down."))),
    );

    let decorator = php2rs_rustfony_messenger::middleware::DeduplicateMiddleware::new(
        LockFactory::new(Arc::clone(&store) as Store),
    );
    let envelope = dedup_envelope();

    let exception: Throwable =
        MessengerException::new(ExceptionClass::Transport, "Could not connect.").into();
    let (stack, _next) = get_throwing_stack_mock(Some(Arc::clone(&exception)));
    let e = decorator
        .handle(envelope, &*stack)
        .expect_err("The send exception must propagate.");
    assert!(Arc::ptr_eq(&exception, &e));

    assert_eq!(1, store.count("save"));
    assert_eq!(1, store.count("delete"));
    assert_eq!(1, store.count("exists"));
}

/// `createRedispatchedEnvelope($onlyDeduplicateInQueue)`: its stamps.
fn redispatched(only_deduplicate_in_queue: bool) -> Vec<Stamp> {
    vec![
        dedup_stamp(only_deduplicate_in_queue),
        Arc::new(ReceivedStamp::new("scheduler_default")),
        Arc::new(TrustStamp::trusted()),
        Arc::new(RedispatchStamp::new()),
    ]
}

/// `new DeduplicateStamp('id', 300.0, $onlyDeduplicateInQueue)`.
fn dedup_stamp(only_deduplicate_in_queue: bool) -> Stamp {
    Arc::new(DeduplicateStamp::with_options(
        "id",
        Some(300.0),
        only_deduplicate_in_queue,
    ))
}

fn in_memory_lock_factory() -> LockFactory {
    LockFactory::new(Arc::new(InMemoryStore::new()))
}

#[rstest]
#[case(false)]
#[case(true)]
fn testTrustedRedispatchIsDeduplicated(#[case] only_deduplicate_in_queue: bool) {
    let transport = Arc::new(InMemoryTransport::new(None, None));
    let mut senders = ServiceMap::<dyn SenderInterface>::default();
    senders.set("async", Arc::clone(&transport) as Arc<dyn SenderInterface>);
    let senders_map = vec![(DUMMY_MESSAGE.to_owned(), vec!["async".to_owned()])];
    let bus = MessageBus::new(vec![
        Arc::new(DeduplicateMiddleware::new(in_memory_lock_factory())),
        Arc::new(SendMessageMiddleware::new(
            Arc::new(SendersLocator::new(senders_map, Arc::new(senders))),
            None,
            true,
        )),
        Arc::new(HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![])),
            true,
            None,
        )),
    ]);
    let sent = || transport.get_sent().unwrap();
    let redispatch = || {
        bus.dispatch(
            dummy_message("Hello"),
            redispatched(only_deduplicate_in_queue),
        )
        .unwrap()
    };

    bus.dispatch(
        dummy_message("Hello"),
        vec![dedup_stamp(only_deduplicate_in_queue)],
    )
    .unwrap();
    redispatch();
    assert_eq!(1, sent().len());

    let received = sent()[0].with_stamp(ReceivedStamp::new("async"));
    bus.dispatch(received.into_object(), vec![]).unwrap();
    redispatch();
    redispatch();
    assert_eq!(2, sent().len());
}

#[test]
fn testTrustedRedispatchHandledInProcessReleasesTheLockOnceHandled() {
    let store: Store = Arc::new(InMemoryStore::new());
    let acquire = {
        let store = Arc::clone(&store);
        move || {
            LockFactory::new(Arc::clone(&store))
                .create_lock("id", Some(300.0), true)
                .acquire(false)
                .unwrap()
        }
    };
    let locked_while_handled = Arc::new(Mutex::new(None));
    let locked = Arc::clone(&locked_while_handled);
    let acquire_in_handler = acquire.clone();
    let handler = HandlerDescriptor::closure(
        move |_| {
            *locked.lock().unwrap() = Some(!acquire_in_handler());
            Ok(Value::Null)
        },
        PhpArray::new(),
    );
    let bus = MessageBus::new(vec![
        Arc::new(DeduplicateMiddleware::new(LockFactory::new(store))),
        Arc::new(SendMessageMiddleware::new(
            Arc::new(SendersLocator::new(
                vec![],
                Arc::new(ServiceMap::<dyn SenderInterface>::default()),
            )),
            None,
            true,
        )),
        Arc::new(HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![(
                DUMMY_MESSAGE.to_owned(),
                vec![handler],
            )])),
            false,
            None,
        )),
    ]);

    bus.dispatch(dummy_message("Hello"), redispatched(false))
        .unwrap();

    assert_eq!(Some(true), *locked_while_handled.lock().unwrap());
    assert!(acquire());
}

#[rstest]
#[case::no_trust_stamp(None)]
// what `unserialize()` gives
#[case::trust_stamp_read_from_a_message(
    Some(TrustStamp::from_properties(&PhpArray::new()).unwrap())
)]
fn testUntrustedRedispatchIsHandledAsReceived(#[case] trust_stamp: Option<TrustStamp>) {
    let decorator = DeduplicateMiddleware::new(in_memory_lock_factory());
    handle(&decorator, dedup_envelope(), true);

    let mut stamps: Vec<Stamp> = vec![received(), Arc::new(RedispatchStamp::new())];
    if let Some(trust_stamp) = trust_stamp {
        stamps.push(Arc::new(trust_stamp));
    }
    handle(&decorator, dedup_envelope().with(stamps), true);
}

#[test]
fn testSynchronousHandlingReleasesTheLock() {
    let handler = HandlerDescriptor::closure(|_| Ok(Value::from("handled")), PhpArray::new());
    let bus = MessageBus::new(vec![
        Arc::new(DeduplicateMiddleware::new(LockFactory::new(Arc::new(
            InMemoryStore::new(),
        )))),
        crate::support::handle_middleware(vec![(DUMMY_MESSAGE, vec![handler])]),
    ]);

    for body in ["first", "second"] {
        let result = bus
            .dispatch(
                dummy_message(body),
                vec![Arc::new(DeduplicateStamp::new("id"))],
            )
            .unwrap();
        assert!(result.last(HandledStamp::CLASS).is_some(), "{body}");
    }
}
