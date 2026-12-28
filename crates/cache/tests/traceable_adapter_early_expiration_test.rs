//! TraceableAdapterEarlyExpirationTest.php at symfony/cache
//! (`time-sensitive`: the clock is mocked). The bus and the computation
//! are those of `early_expiration`.
//!
//! Upstream: symfony/cache Tests/Messenger/TraceableAdapterEarlyExpirationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_cache::dependency_injection::TraceableAdapterObject;
use php2rs_rustfony_cache::messenger::{
    EarlyExpirationDispatcher, EarlyExpirationHandler, MessageCallback,
};
use php2rs_rustfony_cache::{
    AdapterInterface, ArrayAdapter, ChainAdapter, FilesystemAdapter, TraceableAdapter,
};
use psr_cache::CacheItemInterface;
use rstest::rstest;
use symfony_cache_contracts::{ItemInterface, METADATA_EXPIRY};
use symfony_dependency_injection::closure::Closure;

use crate::early_expiration::{Bus, Computation, Pool, current_callable, get, reverse};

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

/// `providePools()`: a single pool or a chain, an asynchronous or a
/// synchronous bus, a computation that saves or not.
#[rstest]
fn testRecomputation(
    #[values(false, true)] chain: bool,
    #[values(false, true)] queued: bool,
    #[values(false, true)] save: bool,
    #[values("object", "array", "closure")] callback_form: &str,
) {
    test_recomputation(chain, queued, save, callback_form, false);
}

/// The `profiler disabled` cases of `providePools()`.
#[rstest]
fn testRecomputation_profiler_disabled(
    #[values(false, true)] chain: bool,
    #[values(false, true)] queued: bool,
) {
    test_recomputation(chain, queued, true, "object", true);
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the parameters of upstream's test"
)]
fn test_recomputation(chain: bool, queued: bool, save: bool, callback_form: &str, disabled: bool) {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let dir = std::env::temp_dir().join(format!(
        "symfony-cache-traceable-early-{chain}-{queued}-{save}-{callback_form}-{disabled}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let filesystem = Arc::new(
        FilesystemAdapter::create(
            b"traceable-early-expiration",
            0,
            Some(&php2rs_compatibility_tools::value::path::from_path(&dir)),
            None,
        )
        .unwrap(),
    );

    let mut adapters: Vec<Arc<dyn AdapterInterface>> = vec![filesystem.clone()];
    let (inner, wrappable): (Arc<dyn AdapterInterface>, Arc<dyn Pool>) = if chain {
        adapters.insert(0, Arc::new(ArrayAdapter::new()));
        let inner = Arc::new(ChainAdapter::new(adapters.clone(), 0).unwrap());
        (inner.clone(), inner)
    } else {
        (filesystem.clone(), filesystem)
    };
    let pool = Arc::new(TraceableAdapter::new(
        inner,
        Some(Arc::new(move || disabled)),
    ));
    let computation = Computation::one_two();
    let callback = form(&computation, callback_form);
    let pool_value = Value::new_object(TraceableAdapterObject(pool.clone()));
    let services = [("pool", &pool_value), ("callback", &computation.object)];
    let handler = Arc::new(EarlyExpirationHandler::new(reverse(&services)));
    let bus = if queued {
        Bus::queued(handler)
    } else {
        Bus::sync(handler)
    };
    let current = current_callable();
    wrappable.wrap_with(
        EarlyExpirationDispatcher::new(bus.clone(), reverse(&services), None),
        pool_value.clone(),
        &current,
    );
    let get = |beta| get(&*pool, &current, b"key", &computation, &callback, beta);

    assert_eq!(Value::Int(1), get(None));
    assert_eq!(1, computation.calls());

    computation.set_save(save);
    let now = if queued { 1 } else { 2 };
    assert_eq!(Value::Int(now), get(Some(f64::INFINITY)));
    assert_eq!(1, bus.dispatched());
    assert_eq!(if queued { 1 } else { 2 }, computation.calls());

    let expiry = Key::from(METADATA_EXPIRY);
    if queued {
        let sent = bus.sent();
        assert_eq!(1, sent.len());
        assert_eq!("pool", sent[0].get_pool());
        let expected = if callback_form == "object" {
            MessageCallback::Function("@callback".to_owned())
        } else {
            MessageCallback::Method("@callback".to_owned(), "__invoke".to_owned())
        };
        assert_eq!(expected, *sent[0].get_callback());
        for adapter in &adapters {
            let item = adapter.get_item(b"key").unwrap();
            assert_eq!(Value::Int(1), item.get());
            assert!(item.get_metadata().get(&expiry).is_some());
        }

        bus.receive(&sent[0]).unwrap();
    }

    assert_eq!(2, computation.calls());
    let last = Value::Int(if save { 2 } else { 1 });
    for adapter in &adapters {
        let item = adapter.get_item(b"key").unwrap();
        assert_eq!(last, item.get());
        assert!(item.get_metadata().get(&expiry).is_some());
    }

    assert_eq!(last, get(Some(0.0)));
    let calls: Vec<_> = pool
        .get_calls()
        .into_iter()
        .filter(|call| call.name == "get")
        .collect();
    if disabled {
        assert_eq!(0, pool.get_calls().len());
    } else {
        let hits: Vec<_> = calls.iter().map(|call| call.hits).collect();
        let misses: Vec<_> = calls.iter().map(|call| call.misses).collect();
        assert_eq!(vec![0, 1, 1], hits);
        assert_eq!(vec![1, 0, 0], misses);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
