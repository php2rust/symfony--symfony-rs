//! EarlyExpirationDispatcherTest.php at symfony/cache. The anonymous
//! computation service is a `CallbackObject` (`__invoke()` gives 123);
//! the bus is an `EarlyExpirationBus` (Messenger's `MessageBus` with no
//! middleware, and the mock that expects one `dispatch($msg)`). A Rust
//! pool's callback is a closure: `static fn () => 345` has no PHP callable
//! behind it, and the dispatcher called directly with
//! `$computationService` gets it as the callable.
//!
//! Upstream: symfony/cache Tests/Messenger/EarlyExpirationDispatcherTest.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use symfony_cache::filesystem_adapter::FilesystemAdapterObject;
use symfony_cache::messenger::{
    CallbackObject, EarlyExpirationBus, EarlyExpirationDispatcher, EarlyExpirationMessage,
};
use symfony_cache::{CacheItem, FilesystemAdapter};
use symfony_cache_contracts::{CacheInterface, Callback};
use symfony_dependency_injection::{Container, ReverseContainer, ServiceLocator};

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
struct Pool {
    dir: PathBuf,
    adapter: Arc<FilesystemAdapter>,
    /// The pool as a container value (one object: services compare by
    /// identity).
    value: Value,
}

impl Pool {
    fn new(test: &str) -> Self {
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

    fn value(&self) -> Value {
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
    fn dispatch(&self, _: EarlyExpirationMessage) -> Result<bool, Throwable> {
        Ok(false)
    }
}

/// `$this->createMock(MessageBusInterface::class)` with
/// `expects($this->once())->method('dispatch')->with($msg)`.
#[derive(Default)]
struct MockBus {
    dispatched: Mutex<Vec<EarlyExpirationMessage>>,
}

impl EarlyExpirationBus for MockBus {
    fn dispatch(&self, message: EarlyExpirationMessage) -> Result<bool, Throwable> {
        self.dispatched.lock().unwrap().push(message);
        Ok(false)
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
    let wrapper_logger = logger.clone();
    let wrapper_save = save_result.clone();
    pool.adapter.set_callback_wrapper(Some(Arc::new(
        move |callback: &mut Callback<'_, CacheItem>, item: &mut CacheItem, save: &mut bool| {
            let result = wrapper_dispatcher.invoke(
                callback,
                None,
                item,
                save,
                &wrapper_pool,
                Some(wrapper_logger.as_ref() as &dyn LoggerInterface),
            );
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
            Some(logger.as_ref() as &dyn LoggerInterface),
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
