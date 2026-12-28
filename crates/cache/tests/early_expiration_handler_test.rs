//! EarlyExpirationHandlerTest.php at symfony/cache (`time-sensitive`: the
//! clock is mocked, so `usleep(30000)` moves it 30 ms). The anonymous
//! computation service is a `CallbackObject`. Messenger's worker of
//! `testWorkerRetriesFailedCallbacks` is a loop that sends a failed message
//! again once.
//!
//! Upstream: symfony/cache Tests/Messenger/EarlyExpirationHandlerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_cache::filesystem_adapter::FilesystemAdapterObject;
use php2rs_rustfony_cache::messenger::{
    CallbackObject, EarlyExpirationDispatcher, EarlyExpirationHandler, EarlyExpirationMessage,
};
use php2rs_rustfony_cache::{CacheItem, Exception, FilesystemAdapter};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_cache_contracts::{CacheInterface, METADATA_CTIME, METADATA_EXPIRY};
use symfony_dependency_injection::{Container, ReverseContainer, ServiceLocator};

use crate::early_expiration::{Bus, Computation, Pool as _, current_callable, get, reverse};
use crate::early_expiration_dispatcher_test::Pool;

#[test]
fn testHandle() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let dir = std::env::temp_dir().join(format!("symfony-cache-handler-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let pool = Arc::new(
        FilesystemAdapter::create(b"", 0, Some(dir.to_string_lossy().as_bytes()), None).unwrap(),
    );
    let pool_value = Value::new_object(FilesystemAdapterObject(pool.clone()));
    let mut item = pool.get_item(b"foo").unwrap();
    item.set(Value::Int(234));

    let computation_service = Value::new_object(CallbackObject::new(
        "CallbackInterface@anonymous",
        Arc::new(|item: &mut CacheItem, _: &mut bool| {
            php2rs_compatibility_tools::value::clock::usleep(30000);
            item.expires_after(Some(Ttl::Seconds(3600)));
            Ok(Value::Int(123))
        }),
    ));

    let container = Container::new(None);
    container
        .set("computation_service", Some(computation_service.clone()))
        .unwrap();
    container
        .set("cache_pool", Some(pool_value.clone()))
        .unwrap();
    let reverse_container =
        ReverseContainer::new(container, Arc::new(ServiceLocator::new(Vec::new())), None);

    let msg = EarlyExpirationMessage::create(
        &reverse_container,
        &computation_service,
        &item,
        &pool_value,
    )
    .unwrap();

    let handler = EarlyExpirationHandler::new(reverse_container);

    handler.invoke(&msg).unwrap();

    let mut metadata = PhpArray::new();
    let value = pool
        .get(
            b"foo",
            &mut |_, _| panic!("the item must be a hit"),
            Some(0.0),
            &mut metadata,
        )
        .unwrap();
    assert!(value.identical(&Value::Int(123)));

    let ctime = php2rs_compatibility_tools::value::ops::to_int(
        metadata.get(&Key::from(METADATA_CTIME)).unwrap(),
    );
    assert!(ctime > 25, "{ctime}");
    let expiry = php2rs_compatibility_tools::value::ops::to_float(
        metadata.get(&Key::from(METADATA_EXPIRY)).unwrap(),
    );
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP compares the int time() with a float"
    )]
    let now = php2rs_compatibility_tools::value::clock::time() as f64;
    assert!(expiry > now, "{expiry}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What `createHandler()` gives.
struct Setup {
    pool: Pool,
    pool_value: Value,
    callback: Value,
    /// How often the callback was called.
    calls: Arc<AtomicUsize>,
    handler: Arc<EarlyExpirationHandler>,
    message: EarlyExpirationMessage,
}

impl Setup {
    /// `createHandler($callback, $lifetime)`; `callback` gets the number
    /// of the call.
    fn new(
        test: &str,
        lifetime: i64,
        callback: impl Fn(usize, &mut CacheItem) -> Result<Value, Throwable> + Send + Sync + 'static,
    ) -> Self {
        let pool = Pool::new(test);
        compute(&pool, b"foo", lifetime, 1000, 234);
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let callback = Value::new_object(CallbackObject::new(
            "Closure",
            Arc::new(move |item: &mut CacheItem, _: &mut bool| {
                callback(counter.fetch_add(1, Ordering::SeqCst) + 1, item)
            }),
        ));
        let pool_value = pool.value();
        let reverse = reverse(&[("callback", &callback), ("cache_pool", &pool_value)]);
        let message = message_of(&reverse, &callback, &pool, b"foo");
        Self {
            handler: Arc::new(EarlyExpirationHandler::new(reverse)),
            pool,
            pool_value,
            callback,
            calls,
            message,
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn services(&self) -> ReverseContainer {
        reverse(&[
            ("callback", &self.callback),
            ("cache_pool", &self.pool_value),
        ])
    }

    fn value_of(&self, key: &[u8]) -> Value {
        self.pool.adapter.get_item(key).unwrap().get()
    }
}

/// `$pool->get($key, ...)` with a computation of `$microseconds`.
fn compute(pool: &Pool, key: &[u8], lifetime: i64, microseconds: i64, value: i64) {
    let mut metadata = PhpArray::new();
    pool.adapter
        .get(
            key,
            &mut |item, _| {
                item.expires_after(Some(Ttl::Seconds(lifetime)));
                php2rs_compatibility_tools::value::clock::usleep(microseconds);
                Ok(Value::Int(value))
            },
            None,
            &mut metadata,
        )
        .unwrap();
}

/// `EarlyExpirationMessage::create()` for the item of `key`.
fn message_of(
    reverse: &ReverseContainer,
    callback: &Value,
    pool: &Pool,
    key: &[u8],
) -> EarlyExpirationMessage {
    let item = pool.adapter.get_item(key).unwrap();
    EarlyExpirationMessage::create(reverse, callback, &item, &pool.value()).unwrap()
}

/// `new \RuntimeException('Failed computation.')`.
fn failure() -> Throwable {
    Exception::logic("Failed computation.")
}

/// A callback that fails the first time.
fn fail_once(call: usize, _: &mut CacheItem) -> Result<Value, Throwable> {
    if call == 1 {
        return Err(failure());
    }
    Ok(Value::from("recovered"))
}

#[test]
fn testFailureWithoutMetadataCanBeRetried() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let setup = Setup::new("no-metadata", 3600, fail_once);
    let message = message_of(&setup.services(), &setup.callback, &setup.pool, b"uncached");

    assert!(setup.handler.invoke(&message).is_err());
    setup.handler.invoke(&message).unwrap();

    assert_eq!(2, setup.calls());
    assert_eq!(Value::from("recovered"), setup.value_of(b"uncached"));
}

#[test]
fn testExpiredMessageIsSkippedAfterFailure() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let setup = Setup::new("expired", 1, fail_once);

    assert!(setup.handler.invoke(&setup.message).is_err());
    php2rs_compatibility_tools::value::clock::sleep(2);
    assert!(setup.handler.invoke(&setup.message).unwrap().is_none());

    assert_eq!(1, setup.calls());
    assert!(!setup.pool.adapter.has_item(b"foo").unwrap());
}

/// The handler, the messages of other items and the replacement message
/// that the callback uses while it computes.
type Nested = (
    Arc<EarlyExpirationHandler>,
    Vec<EarlyExpirationMessage>,
    EarlyExpirationMessage,
);

#[test]
fn testFailureDoesNotClearReplacementComputation() {
    for evict_original in [false, true] {
        let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
        let failure = failure();
        let thrown = failure.clone();
        let nested: Arc<OnceLock<Nested>> = Arc::default();
        let inner = nested.clone();
        let setup = Setup::new(
            &format!("replacement-{evict_original}"),
            3600,
            move |call, _| {
                assert!(call <= 3, "Too many callback calls.");
                if call == 1 {
                    let (handler, others, replacement) = inner.get().unwrap();
                    for message in others {
                        handler.invoke(message)?;
                    }
                    handler.invoke(replacement)?;
                    return Err(thrown.clone());
                }
                Ok(Value::from("recovered"))
            },
        );

        let other_calls = Arc::new(AtomicUsize::new(0));
        let counter = other_calls.clone();
        let other_callback = Value::new_object(CallbackObject::new(
            "Closure",
            Arc::new(move |_: &mut CacheItem, _: &mut bool| {
                assert!(
                    counter.fetch_add(1, Ordering::SeqCst) < 102,
                    "Too many callback calls."
                );
                Ok(Value::Int(0))
            }),
        ));
        let services = || {
            reverse(&[
                ("callback", &setup.callback),
                ("cache_pool", &setup.pool_value),
                ("other_callback", &other_callback),
            ])
        };
        let reverse = services();
        let handler = Arc::new(EarlyExpirationHandler::new(services()));

        let mut others = Vec::new();
        let replacement = if evict_original {
            for i in 0..100 {
                let key = format!("other-{i}").into_bytes();
                compute(&setup.pool, &key, 3600, 1000, 0);
                others.push(message_of(&reverse, &other_callback, &setup.pool, &key));
            }
            EarlyExpirationMessage::create(
                &reverse,
                &setup.callback,
                setup.message.get_item(),
                &setup.pool_value,
            )
            .unwrap()
        } else {
            setup.pool.adapter.delete_item(b"foo").unwrap();
            compute(&setup.pool, b"foo", 7200, 2000, 345);
            message_of(&reverse, &setup.callback, &setup.pool, b"foo")
        };
        assert!(nested.set((handler.clone(), others, replacement)).is_ok());
        let (_, others, replacement) = nested.get().unwrap();

        let error = handler.invoke(&setup.message).err().unwrap();
        assert!(Arc::ptr_eq(&failure, &error), "{error}");

        assert_eq!(Value::from("recovered"), setup.value_of(b"foo"));
        handler.invoke(replacement).unwrap();
        assert_eq!(2, setup.calls());

        if evict_original {
            let other_calls = || other_calls.load(Ordering::SeqCst);
            assert_eq!(100, other_calls());
            handler.invoke(&others[99]).unwrap();
            assert_eq!(100, other_calls());
            handler.invoke(&others[0]).unwrap();
            assert_eq!(101, other_calls());
        }
    }
}

/// Upstream fails with a `\RuntimeException`, then with an `\Error`; both
/// are an error here.
#[test]
fn testWorkerRetriesFailedCallbacks() {
    type Computing = Arc<OnceLock<(Arc<Bus>, EarlyExpirationMessage)>>;

    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let current_retry = Arc::new(AtomicUsize::new(0));
    let retries: Arc<Mutex<Vec<usize>>> = Arc::default();
    let while_computing: Computing = Arc::default();
    let (retry, seen, computing) = (
        current_retry.clone(),
        retries.clone(),
        while_computing.clone(),
    );
    let setup = Setup::new("worker", 3600, move |call, item| {
        assert!(call <= 3, "Too many callback calls.");
        seen.lock().unwrap().push(retry.load(Ordering::SeqCst));
        if call == 1 {
            let (bus, message) = computing.get().unwrap();
            // a duplicate that arrives during the computation is skipped
            assert_eq!(0, bus.receive(message)?.results.len());
            return Err(failure());
        }
        item.expires_after(Some(Ttl::Seconds(3600)));
        Ok(Value::from("recovered"))
    });

    let bus = Bus::queued(setup.handler.clone());
    let current = current_callable();
    setup.pool.adapter.wrap_with(
        EarlyExpirationDispatcher::new(bus.clone(), setup.services(), None),
        setup.pool_value.clone(),
        &current,
    );
    *current.lock().unwrap() = Some(setup.callback.clone());
    let mut metadata = PhpArray::new();
    let value = setup
        .pool
        .adapter
        .get(
            b"foo",
            &mut |_, _| panic!("the worker computes"),
            Some(f64::INFINITY),
            &mut metadata,
        )
        .unwrap();
    assert_eq!(Value::Int(234), value);
    let message = bus.sent().remove(0);
    assert!(while_computing.set((bus.clone(), message.clone())).is_ok());

    for retry in 0..2 {
        current_retry.store(retry, Ordering::SeqCst);
        if bus.receive(&message).is_ok() {
            break;
        }
    }

    assert_eq!(vec![0, 1], *retries.lock().unwrap());
    assert_eq!(2, setup.calls());
    assert_eq!(Value::from("recovered"), setup.value_of(b"foo"));
    bus.receive(&message).unwrap();
    assert_eq!(2, setup.calls());
}

#[test]
fn testHandleReturnsValueWithoutSavingWhenCallbackDisablesSaving() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let pool = Pool::new("no-saving");
    let mut item = pool.adapter.get_item(b"bar").unwrap();
    item.set(Value::Int(234));
    pool.adapter.save(&item);

    let computation = Computation::new([Ok(Value::Int(123))]);
    computation.set_save(false);
    let pool_value = pool.value();
    let services = || {
        reverse(&[
            ("computation_service", &computation.object),
            ("cache_pool", &pool_value),
        ])
    };
    let bus = Bus::sync(Arc::new(EarlyExpirationHandler::new(services())));
    let current = current_callable();
    pool.adapter.wrap_with(
        EarlyExpirationDispatcher::new(bus, services(), None),
        pool_value.clone(),
        &current,
    );

    let adapter: &FilesystemAdapter = &pool.adapter;
    let infinity = Some(f64::INFINITY);
    let form = &computation.object;
    let value = get(adapter, &current, b"bar", &computation, form, infinity);

    assert_eq!(1, computation.calls());
    assert_eq!(Value::Int(234), adapter.get_item(b"bar").unwrap().get());
    assert_eq!(Value::Int(123), value);
}
