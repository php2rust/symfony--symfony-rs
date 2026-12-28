//! EarlyExpirationDispatcherTest.php at symfony/cache. The anonymous
//! computation service is a `CallbackObject` (`__invoke()` gives 123);
//! the bus is an `EarlyExpirationBus` (Messenger's `MessageBus` with no
//! middleware, and the mock that expects one `dispatch($msg)`). A Rust
//! pool's callback is a closure: `static fn () => 345` has no PHP callable
//! behind it, and the dispatcher called directly with
//! `$computationService` gets it as the callable.
//!
//! Upstream: symfony/cache Tests/Messenger/EarlyExpirationDispatcherTest.php

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::array_adapter::ArrayAdapterObject;
use php2rs_rustfony_cache::filesystem_adapter::FilesystemAdapterObject;
use php2rs_rustfony_cache::messenger::{
    CallbackObject, EarlyExpirationBus, EarlyExpirationDispatcher, EarlyExpirationEnvelope,
    EarlyExpirationHandler, EarlyExpirationMessage, EarlyExpirationResult,
};
use php2rs_rustfony_cache::{ArrayAdapter, CacheItem, FilesystemAdapter, WrapperContext};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use symfony_cache_contracts::{CacheInterface, Callback};
use symfony_dependency_injection::{Container, ReverseContainer, ServiceLocator};

use crate::early_expiration::{Bus, Computation, Pool as _, current_callable, get, reverse};

/// `final class TestLogger extends AbstractLogger`: `$records`.
#[derive(Default)]
struct TestLogger {
    records: Mutex<Vec<(&'static str, String, Context)>>,
}

impl LoggerInterface for TestLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.records
            .lock()
            .unwrap()
            .push((level.as_str(), message.to_owned(), context));
    }
}

fn key_context(key: &str) -> Context {
    vec![("key".to_owned(), ContextValue::from(key))]
}

/// `new FilesystemAdapter()` in a directory of its own, removed after.
pub struct Pool {
    dir: PathBuf,
    pub adapter: Arc<FilesystemAdapter>,
    /// The pool as a container value (one object: services compare by
    /// identity).
    value: Value,
}

impl Pool {
    pub fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "symfony-cache-dispatcher-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let pool = FilesystemAdapter::create(b"", 0, Some(dir.to_string_lossy().as_bytes()), None)
            .unwrap();
        let pool = Arc::new(pool);
        let value = Value::new_object(FilesystemAdapterObject(pool.clone()));
        Self {
            dir,
            adapter: pool,
            value,
        }
    }

    pub fn value(&self) -> Value {
        self.value.clone()
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `new class { public function __invoke(CacheItem $item) { return 123; } }`.
fn computation_service() -> Value {
    Value::new_object(CallbackObject::new(
        "class@anonymous",
        Arc::new(|_: &mut CacheItem, _: &mut bool| Ok(Value::Int(123))),
    ))
}

fn reverse_container(computation_service: &Value, pool: &Value) -> ReverseContainer {
    let container = Container::new(None);
    container
        .set("computation_service", Some(computation_service.clone()))
        .unwrap();
    container.set("cache_pool", Some(pool.clone())).unwrap();
    ReverseContainer::new(container, Arc::new(ServiceLocator::new(Vec::new())), None)
}

/// `new MessageBus()`: no middleware, so no `HandledStamp`.
struct MessageBus;

impl EarlyExpirationBus for MessageBus {
    fn dispatch(&self, _: EarlyExpirationMessage) -> Result<EarlyExpirationEnvelope, Throwable> {
        Ok(EarlyExpirationEnvelope::default())
    }
}

/// `$this->createMock(MessageBusInterface::class)` with
/// `expects($this->once())->method('dispatch')->with($msg)`.
#[derive(Default)]
struct MockBus {
    dispatched: Mutex<Vec<EarlyExpirationMessage>>,
}

impl EarlyExpirationBus for MockBus {
    fn dispatch(
        &self,
        message: EarlyExpirationMessage,
    ) -> Result<EarlyExpirationEnvelope, Throwable> {
        self.dispatched.lock().unwrap().push(message);
        Ok(EarlyExpirationEnvelope::default())
    }
}

#[test]
fn testFetch() {
    let logger = Arc::new(TestLogger::default());
    let pool = Pool::new("fetch");
    pool.adapter.set_logger(logger.clone());

    let _item = pool.adapter.get_item(b"foo").unwrap();

    let computation_service = computation_service();
    let reverse_container = reverse_container(&computation_service, &pool.value());

    let dispatcher = Arc::new(EarlyExpirationDispatcher::new(
        Arc::new(MessageBus),
        reverse_container,
        None,
    ));

    let save_result = Arc::new(Mutex::new(None));
    let wrapper_dispatcher = dispatcher;
    let wrapper_pool = pool.value();
    let wrapper_save = save_result.clone();
    pool.adapter.set_callback_wrapper(Some(Arc::new(
        move |callback: &mut Callback<'_, CacheItem>,
              item: &mut CacheItem,
              save: &mut bool,
              context: &mut WrapperContext<'_>| {
            let result =
                wrapper_dispatcher.invoke(callback, None, item, save, &wrapper_pool, context);
            *wrapper_save.lock().unwrap() = Some(*save);
            result
        },
    )));

    let mut metadata = PhpArray::new();
    let value = pool
        .adapter
        .get(b"foo", &mut |_, _| Ok(Value::Int(345)), None, &mut metadata)
        .unwrap();
    assert!(value.identical(&Value::Int(345)));
    assert_eq!(*save_result.lock().unwrap(), Some(true));

    let expected = vec![(
        "info",
        "Computing item \"{key}\" online: item is stale".to_owned(),
        key_context("foo"),
    )];
    assert_eq!(*logger.records.lock().unwrap(), expected);
}

#[test]
fn testEarlyExpiration() {
    let logger = Arc::new(TestLogger::default());
    let pool = Pool::new("early-expiration");
    pool.adapter.set_logger(logger.clone());

    let mut item = pool.adapter.get_item(b"foo").unwrap();
    item.set(Value::Int(789));
    pool.adapter.save(&item);
    let mut item = pool.adapter.get_item(b"foo").unwrap();

    let computation_service = computation_service();
    let reverse_container = reverse_container(&computation_service, &pool.value());
    let msg = EarlyExpirationMessage::create(
        &reverse_container,
        &computation_service,
        &item,
        &pool.value(),
    )
    .unwrap();

    let bus = Arc::new(MockBus::default());
    let dispatcher = EarlyExpirationDispatcher::new(bus.clone(), reverse_container, None);

    let mut save_result = true;
    let service = computation_service.clone();
    let mut callback = move |item: &mut CacheItem, save: &mut bool| {
        CallbackObject::of(&service).unwrap().invoke(item, save)
    };
    dispatcher
        .invoke(
            &mut callback,
            Some(&computation_service),
            &mut item,
            &mut save_result,
            &pool.value(),
            &mut WrapperContext {
                set_metadata: &mut |_, _| {},
                logger: Some(logger.as_ref()),
                beta: None,
                chain: None,
            },
        )
        .unwrap();

    assert!(!save_result);

    let sent = bus.dispatched.lock().unwrap();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].get_pool(), msg.get_pool());
    assert_eq!(sent[0].get_callback(), msg.get_callback());
    assert_eq!(sent[0].get_item().get_key(), msg.get_item().get_key());
    assert!(sent[0].get_item().get().identical(&msg.get_item().get()));

    let expected = vec![(
        "info",
        "Item \"{key}\" sent for recomputation".to_owned(),
        key_context("foo"),
    )];
    assert_eq!(*logger.records.lock().unwrap(), expected);
}

/// A pool as a container value whose `save()` fails: its directory is a
/// file.
fn failing_pool(dir: &Path) -> Value {
    let dir = dir.join("failing");
    let pool =
        FilesystemAdapter::create(b"", 0, Some(dir.to_string_lossy().as_bytes()), None).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::write(&dir, b"").unwrap();
    assert!(!pool.save(&pool.get_item(b"foo").unwrap()));
    Value::new_object(FilesystemAdapterObject(Arc::new(pool)))
}

#[test]
fn testUnreversiblePoolIsComputedOnline() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let pool = ArrayAdapter::new();
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::Int(234));
    pool.save(&item);
    let mut item = pool.get_item(b"foo").unwrap();

    let computation = Computation::new([Ok(Value::Int(1)), Ok(Value::Int(2))]);
    let bus = Arc::new(MockBus::default());
    let dispatcher = EarlyExpirationDispatcher::new(
        bus.clone(),
        reverse(&[("computation_service", &computation.object)]),
        None,
    );
    let logger = TestLogger::default();
    let mut save = true;

    let value = dispatcher
        .invoke(
            &mut |item, save| computation.invoke(item, save),
            Some(&computation.object),
            &mut item,
            &mut save,
            &Value::new_object(ArrayAdapterObject(pool)),
            &mut WrapperContext {
                set_metadata: &mut |_, _| {},
                logger: Some(&logger),
                beta: None,
                chain: None,
            },
        )
        .unwrap();

    assert_eq!(Value::Int(1), value);
    assert!(save);
    assert_eq!(1, computation.calls());
    assert_eq!(0, bus.dispatched.lock().unwrap().len());
    assert_eq!(
        vec![(
            "info",
            "Computing item \"{key}\" online: callback or pool cannot be reversed".to_owned(),
            key_context("foo"),
        )],
        *logger.records.lock().unwrap()
    );
}

/// `$pool->failSave`: the pool of the container, which the handler saves
/// to, is one whose directory cannot be written ([`failing_pool`]).
///
/// `$observer` and `$tupleObserver` return no `EarlyExpirationResult`, so
/// a bus gives nothing for them; `$foreignObserver` gives the result of
/// another item.
#[test]
fn testSynchronousEarlyExpirationReturnsNullAndSkipsDuplicates() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let pool = Pool::new("null-sync");
    let mut metadata = PhpArray::new();
    pool.adapter
        .get(
            b"null-sync",
            &mut |item, _| {
                item.expires_after(Some(Ttl::Seconds(3600)));
                php2rs_compatibility_tools::value::clock::usleep(1000);
                Ok(Value::Int(234))
            },
            None,
            &mut metadata,
        )
        .unwrap();

    let callback = Computation::new([Ok(Value::Null), Ok(Value::Null)]);
    let failing = failing_pool(&pool.dir);
    let handler = Arc::new(EarlyExpirationHandler::new(reverse(&[
        ("callback", &callback.object),
        ("pool", &failing),
    ])));
    let foreign = EarlyExpirationResult::new(pool.adapter.get_item(b"unrelated").unwrap());
    let bus = Bus::sync(handler).with_result(foreign);
    let dispatcher = EarlyExpirationDispatcher::new(
        bus,
        reverse(&[("callback", &callback.object), ("pool", &failing)]),
        None,
    );
    let current = current_callable();
    pool.adapter.wrap_with(dispatcher, failing, &current);

    let infinity = Some(f64::INFINITY);
    let cache: &FilesystemAdapter = &pool.adapter;
    let form = &callback.object;
    assert_eq!(
        Value::Null,
        get(cache, &current, b"null-sync", &callback, form, infinity)
    );
    let saved = || pool.adapter.get_item(b"null-sync").unwrap().get();
    assert_eq!(Value::Int(234), saved());
    assert_eq!(
        Value::Int(234),
        get(cache, &current, b"null-sync", &callback, form, infinity)
    );
    assert_eq!(1, callback.calls());
}

#[test]
fn testAsynchronousEarlyExpirationPreservesCurrentValue() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let pool = Pool::new("null-async");
    let mut item = pool.adapter.get_item(b"null-async").unwrap();
    item.set(Value::Int(234));
    pool.adapter.save(&item);

    let callback = Computation::new([Ok(Value::Null)]);
    let pool_value = pool.value();
    let services = || reverse(&[("callback", &callback.object), ("pool", &pool_value)]);
    let current = current_callable();
    let infinity = Some(f64::INFINITY);
    let cache: &FilesystemAdapter = &pool.adapter;
    let form = &callback.object;

    let dispatcher = EarlyExpirationDispatcher::new(Arc::new(MessageBus), services(), None);
    pool.adapter.wrap_with(dispatcher, pool.value(), &current);
    assert_eq!(
        Value::Int(234),
        get(cache, &current, b"null-async", &callback, form, infinity)
    );
    assert_eq!(0, callback.calls());

    let bus = Bus::queued(Arc::new(EarlyExpirationHandler::new(services())));
    let dispatcher = EarlyExpirationDispatcher::new(bus.clone(), services(), None);
    pool.adapter.wrap_with(dispatcher, pool.value(), &current);
    assert_eq!(
        Value::Int(234),
        get(cache, &current, b"null-async", &callback, form, infinity)
    );
    assert_eq!(0, callback.calls());
    assert_eq!(1, bus.sent().len());

    bus.receive(&bus.sent()[0]).unwrap();

    assert_eq!(1, callback.calls());
    assert!(pool.adapter.has_item(b"null-async").unwrap());
    let mut metadata = PhpArray::new();
    let value = pool
        .adapter
        .get(
            b"null-async",
            &mut |_, _| panic!("the item must be a hit"),
            Some(0.0),
            &mut metadata,
        )
        .unwrap();
    assert_eq!(Value::Null, value);
}
