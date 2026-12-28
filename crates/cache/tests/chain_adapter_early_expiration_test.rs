//! ChainAdapterEarlyExpirationTest.php at symfony/cache (`time-sensitive`:
//! the clock is mocked). The bus and the computation are those of
//! `early_expiration`.
//!
//! Upstream: symfony/cache Tests/Messenger/ChainAdapterEarlyExpirationTest.php

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::clock::MockClock;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_cache::chain_adapter::ChainAdapterObject;
use php2rs_rustfony_cache::lock_registry::LockRegistry;
use php2rs_rustfony_cache::messenger::{
    EarlyExpirationDispatcher, EarlyExpirationHandler, EarlyExpirationMessage, MessageCallback,
};
use php2rs_rustfony_cache::{
    AdapterInterface, ArrayAdapter, CacheItem, CallbackWrapper, ChainAdapter, FilesystemAdapter,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use rstest::rstest;
use symfony_cache_contracts::{CacheInterface, ItemInterface, METADATA_CTIME, METADATA_EXPIRY};
use symfony_dependency_injection::closure::Closure;

use crate::early_expiration::{
    Bus, Callable, Computation, Pool as _, current_callable, get, reverse,
};

/// `createChain()`, in a directory of the test's own, and `createBus()`.
struct Setup {
    dir: PathBuf,
    pool: Arc<ChainAdapter>,
    adapters: [Arc<dyn AdapterInterface>; 2],
    /// The last of the adapters.
    slow: Arc<FilesystemAdapter>,
    pool_value: Value,
    current: Callable,
    _clock: MockClock,
}

impl Setup {
    fn new(test: &str) -> Self {
        Self::with_lifetimes(test, [0, 0], 0)
    }

    fn with_lifetimes(test: &str, [fast, slow]: [i64; 2], chain: i64) -> Self {
        let clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
        let dir = std::env::temp_dir().join(format!(
            "symfony-cache-chain-early-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let slow = FilesystemAdapter::create(
            b"chain-early-expiration",
            slow,
            Some(&php2rs_compatibility_tools::value::path::from_path(&dir)),
            None,
        )
        .unwrap();
        let slow = Arc::new(slow);
        let adapters: [Arc<dyn AdapterInterface>; 2] = [
            Arc::new(ArrayAdapter::with_options(fast, true, 0.0, 0, None).unwrap()),
            slow.clone(),
        ];
        let pool = Arc::new(ChainAdapter::new(adapters.to_vec(), chain).unwrap());
        Self {
            dir,
            pool_value: Value::new_object(ChainAdapterObject(pool.clone())),
            pool,
            adapters,
            slow,
            current: current_callable(),
            _clock: clock,
        }
    }

    /// `createBus($pool, $computation, $async, $registerPool)`.
    fn create_bus(&self, computation: &Computation, queued: bool) -> Arc<Bus> {
        let services = [
            ("pool", &self.pool_value),
            ("callback", &computation.object),
        ];
        let handler = Arc::new(EarlyExpirationHandler::new(reverse(&services)));
        let bus = if queued {
            Bus::queued(handler)
        } else {
            Bus::sync(handler)
        };
        self.pool.wrap_with(
            EarlyExpirationDispatcher::new(bus.clone(), reverse(&services), None),
            self.pool_value.clone(),
            &self.current,
        );
        bus
    }

    fn get(&self, computation: &Computation, form: &Value, beta: Option<f64>) -> Value {
        get(&*self.pool, &self.current, b"key", computation, form, beta)
    }

    /// `$pool->get($key, static fn () => $value, $beta)`: an anonymous
    /// closure.
    fn get_value(&self, key: &[u8], value: &Value, beta: Option<f64>) -> Value {
        let mut metadata = PhpArray::new();
        self.pool
            .get(key, &mut |_, _| Ok(value.clone()), beta, &mut metadata)
            .unwrap()
    }

    /// `snapshot($adapters)`.
    fn snapshot(&self) -> Vec<(bool, Value, PhpArray)> {
        self.adapters
            .iter()
            .map(|adapter| {
                let item = adapter.get_item(b"key").unwrap();
                (item.is_hit(), item.get(), item.get_metadata())
            })
            .collect()
    }

    fn assert_values(&self, key: &[u8], value: &Value) {
        for adapter in &self.adapters {
            let item = adapter.get_item(key).unwrap();
            assert!(item.is_hit());
            assert_eq!(*value, item.get());
        }
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        self.pool.set_callback_wrapper(None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The computation as `$callbackForm`: the object, `[$computation,
/// '__invoke']` or `$computation(...)`.
fn form(computation: &Computation, form: &str) -> Value {
    let method = Value::Array(PhpArray::list([
        computation.object.clone(),
        Value::from("__invoke"),
    ]));
    match form {
        "object" => computation.object.clone(),
        "array" => method,
        _ => Value::new_object(Closure::from_callable(method, |_| Ok(Value::Null))),
    }
}

#[rstest]
fn testAsynchronousRecomputation(
    #[values("object", "array", "closure")] callback_form: &str,
    // A finite beta lets only the last adapter elect the item.
    #[values((true, f64::MAX), (false, f64::INFINITY))] (clear_upper_layers, beta): (bool, f64),
) {
    let setup = Setup::new(&format!("async-{callback_form}-{clear_upper_layers}"));
    let computation = Computation::one_two();
    let callback = form(&computation, callback_form);
    let bus = setup.create_bus(&computation, true);

    assert_eq!(Value::Int(1), setup.get(&computation, &callback, None));
    assert_eq!(1, computation.calls());
    assert_eq!(0, bus.sent().len());

    if clear_upper_layers {
        setup.adapters[0].clear();
    }

    let before = setup.snapshot();
    let value = setup.get(&computation, &callback, Some(beta));

    let sent: Vec<EarlyExpirationMessage> = bus.sent();
    assert_eq!(1, sent.len());
    assert_eq!(Value::Int(1), value);
    assert_eq!(1, computation.calls());
    assert_eq!(before, setup.snapshot());

    assert_eq!("pool", sent[0].get_pool());
    let expected = if callback_form == "object" {
        MessageCallback::Function("@callback".to_owned())
    } else {
        MessageCallback::Method("@callback".to_owned(), "__invoke".to_owned())
    };
    assert_eq!(expected, *sent[0].get_callback());

    bus.receive(&sent[0]).unwrap();

    assert_eq!(2, computation.calls());
    let metadata = setup.adapters[1].get_item(b"key").unwrap().get_metadata();
    let ctime = metadata
        .get(&Key::from(METADATA_CTIME))
        .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
    assert!(ctime > 0);
    setup.assert_values(b"key", &Value::Int(2));
}

#[test]
fn testSynchronousRecomputationReturnsAndCachesNull() {
    let setup = Setup::new("null");
    let computation = Computation::new([Ok(Value::Int(1)), Ok(Value::Null)]);
    let bus = setup.create_bus(&computation, false);
    let callback = &computation.object;

    assert_eq!(Value::Int(1), setup.get(&computation, callback, None));
    assert_eq!(
        Value::Null,
        setup.get(&computation, callback, Some(f64::INFINITY))
    );
    assert_eq!(1, bus.dispatched());
    assert_eq!(2, computation.calls());
    setup.assert_values(b"key", &Value::Null);
    for (_, _, metadata) in setup.snapshot() {
        assert!(metadata.get(&Key::from(METADATA_EXPIRY)).is_some());
    }
}

#[rstest]
#[case::queued(true)]
#[case::sync(false)]
fn testRecomputationCanSkipSaving(#[case] queued: bool) {
    let setup = Setup::new(&format!("skip-saving-{queued}"));
    let computation = Computation::one_two();
    let bus = setup.create_bus(&computation, queued);
    let callback = &computation.object;

    assert_eq!(Value::Int(1), setup.get(&computation, callback, None));
    let before = setup.snapshot();
    computation.set_save(false);

    assert_eq!(
        Value::Int(if queued { 1 } else { 2 }),
        setup.get(&computation, callback, Some(f64::INFINITY))
    );
    if queued {
        let sent = bus.sent();
        assert_eq!(1, sent.len());
        bus.receive(&sent[0]).unwrap();
    }
    assert_eq!(2, computation.calls());
    assert_eq!(before, setup.snapshot());
}

#[test]
fn testUnreversibleCallbackIsComputedOnline() {
    let setup = Setup::new("unreversible-callback");
    let computation = Computation::one_two();
    let bus = setup.create_bus(&computation, true);

    assert_eq!(
        Value::Int(1),
        setup.get(&computation, &computation.object, None)
    );
    let online = Value::from("online");
    assert_eq!(
        online,
        setup.get_value(b"key", &online, Some(f64::INFINITY))
    );
    assert_eq!(0, bus.sent().len());
    setup.assert_values(b"key", &online);
}

#[test]
fn testUnreversiblePoolIsComputedOnline() {
    let setup = Setup::new("unreversible-pool");
    let computation = Computation::one_two();
    let services = [("callback", &computation.object)];
    let bus = Bus::queued(Arc::new(EarlyExpirationHandler::new(reverse(&services))));
    setup.pool.wrap_with(
        EarlyExpirationDispatcher::new(bus.clone(), reverse(&services), None),
        setup.pool_value.clone(),
        &setup.current,
    );
    let callback = &computation.object;

    assert_eq!(Value::Int(1), setup.get(&computation, callback, None));
    setup.adapters[0].clear();

    assert_eq!(Value::Int(2), setup.get(&computation, callback, Some(1e12)));
    assert_eq!(2, computation.calls());
    assert_eq!(0, bus.sent().len());
    setup.assert_values(b"key", &Value::Int(2));
}

#[test]
fn testOnlineLockingPreservesPropagationLifetimeAndSaveFlag() {
    let setup = Setup::with_lifetimes("locking", [200, 300], 100);
    let computation = Computation::one_two();
    let bus = setup.create_bus(&computation, true);

    // the backend that upstream's wrapper gets is the last pool
    let slow = setup.slow.clone();
    let locking: CallbackWrapper = Arc::new(move |callback, item, save, context| {
        LockRegistry::compute(
            callback,
            item,
            save,
            &*slow,
            Some(&mut *context.set_metadata),
            context.logger,
            context.beta,
        )
    });
    let services = [
        ("pool", &setup.pool_value),
        ("callback", &computation.object),
    ];
    setup.pool.wrap_with(
        EarlyExpirationDispatcher::new(bus.clone(), reverse(&services), Some(locking)),
        setup.pool_value.clone(),
        &setup.current,
    );

    let value = Value::from("value");
    assert_eq!(value, setup.get_value(b"key", &value, None));
    let metadata = setup.adapters[0].get_item(b"key").unwrap().get_metadata();
    let expiry = php2rs_compatibility_tools::value::ops::to_float(
        metadata.get(&Key::from(METADATA_EXPIRY)).unwrap(),
    );
    let expected = php2rs_compatibility_tools::value::clock::microtime() + 100.0;
    assert!((expected - expiry).abs() < 1.0, "{expiry}");

    let mut metadata = PhpArray::new();
    let unsaved = setup
        .pool
        .get(
            b"other",
            &mut |_, save| {
                *save = false;
                Ok(Value::from("unsaved"))
            },
            None,
            &mut metadata,
        )
        .unwrap();
    assert_eq!(Value::from("unsaved"), unsaved);
    for adapter in &setup.adapters {
        assert!(!adapter.has_item(b"other").unwrap());
    }
    assert_eq!(0, bus.sent().len());
}

#[test]
fn testComputationCanBeRetriedAfterFailure() {
    let setup = Setup::new("retry");
    let failure = php2rs_rustfony_cache::Exception::logic("Failed computation.");
    let computation = Computation::new([Err(failure.clone()), Ok(Value::Int(2))]);
    let bus = setup.create_bus(&computation, true);

    let mut metadata = PhpArray::new();
    let error = setup
        .pool
        .get(
            b"key",
            &mut |item, save| computation.invoke(item, save),
            None,
            &mut metadata,
        )
        .unwrap_err();
    assert!(Arc::ptr_eq(&failure, &error));

    assert_eq!(
        Value::Int(2),
        setup.get(&computation, &computation.object, None)
    );
    assert_eq!(2, computation.calls());
    assert_eq!(0, bus.sent().len());
    setup.assert_values(b"key", &Value::Int(2));
}

#[test]
fn testRecursiveComputationKeepsSaveFlagsSeparate() {
    let setup = Setup::new("recursive");
    let computation = Computation::one_two();
    let bus = setup.create_bus(&computation, true);
    let saved = Value::from("saved");

    let mut metadata = PhpArray::new();
    let value = setup
        .pool
        .get(
            b"outer",
            &mut |_, _| {
                let mut metadata = PhpArray::new();
                let inner = setup.pool.get(
                    b"inner",
                    &mut |_, save| {
                        *save = false;
                        Ok(Value::from("unsaved"))
                    },
                    None,
                    &mut metadata,
                )?;
                assert_eq!(Value::from("unsaved"), inner);
                assert!(!setup.pool.has_item(b"inner").unwrap());

                Ok(setup.get_value(b"inner", &saved, None))
            },
            None,
            &mut metadata,
        )
        .unwrap();

    assert_eq!(saved, value);
    assert_eq!(0, bus.sent().len());
    setup.assert_values(b"inner", &saved);
    setup.assert_values(b"outer", &saved);
}

#[test]
fn testCallbackWrapperCanBeRestored() {
    let setup = Setup::new("restored");
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let wrapper: CallbackWrapper = Arc::new(move |callback, item: &mut CacheItem, save, _| {
        counter.fetch_add(1, Ordering::SeqCst);
        callback(item, save)
    });
    let previous = setup.pool.set_callback_wrapper(Some(wrapper.clone()));

    let first = Value::from("first");
    assert_eq!(first, setup.get_value(b"first", &first, None));
    let restored = setup.pool.set_callback_wrapper(previous).unwrap();
    assert!(Arc::ptr_eq(&wrapper, &restored));
    let second = Value::from("second");
    assert_eq!(second, setup.get_value(b"second", &second, None));
    assert_eq!(1, calls.load(Ordering::SeqCst));
}
