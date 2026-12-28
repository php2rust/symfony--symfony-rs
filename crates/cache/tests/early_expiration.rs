//! What the `EarlyExpiration*Test`s share: the `EarlyExpirationComputation`
//! fixture ([`Computation`]), and Messenger's `MessageBus` with a
//! `HandleMessageMiddleware`, and an `InMemoryTransport` before it for
//! the asynchronous tests ([`Bus`]). The PHP callable that `get()` is
//! called with goes to the dispatcher through [`Callable`], since a Rust
//! pool's callback is a closure.
//!
//! Upstream: symfony/cache Tests/Fixtures/EarlyExpirationComputation.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::messenger::{
    CallbackObject, EarlyExpirationBus, EarlyExpirationDispatcher, EarlyExpirationEnvelope,
    EarlyExpirationHandler, EarlyExpirationMessage, EarlyExpirationResult,
};
use php2rs_rustfony_cache::{CacheItem, CallbackWrapper, ChainAdapter, FilesystemAdapter};
use psr_cache::{CacheItemInterface, Throwable, Ttl};
use symfony_cache_contracts::CacheInterface;
use symfony_dependency_injection::{Container, ReverseContainer, ServiceLocator};

/// `new EarlyExpirationComputation($values)`.
pub struct Computation {
    /// The computation as a PHP object.
    pub object: Value,
    calls: Arc<AtomicUsize>,
    save: Arc<AtomicBool>,
}

impl Computation {
    pub fn new(values: impl Into<Vec<Result<Value, Throwable>>>) -> Self {
        let values = values.into();
        let calls = Arc::new(AtomicUsize::new(0));
        let save = Arc::new(AtomicBool::new(true));
        let (counter, saves) = (calls.clone(), save.clone());
        let object = Value::new_object(CallbackObject::new(
            "Symfony\\Component\\Cache\\Tests\\Fixtures\\EarlyExpirationComputation",
            Arc::new(move |item: &mut CacheItem, save: &mut bool| {
                item.expires_after(Some(Ttl::Seconds(3600)));
                // Ensure a non-zero computation time for probabilistic early expiration.
                php2rs_compatibility_tools::value::clock::usleep(1000);
                *save = saves.load(Ordering::SeqCst);
                values[counter.fetch_add(1, Ordering::SeqCst)].clone()
            }),
        ));
        Self {
            object,
            calls,
            save,
        }
    }

    /// `[1, 2]`, the default values.
    pub fn one_two() -> Self {
        Self::new([Ok(Value::Int(1)), Ok(Value::Int(2))])
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// `$computation->save = $save`.
    pub fn set_save(&self, save: bool) {
        self.save.store(save, Ordering::SeqCst);
    }

    pub fn invoke(&self, item: &mut CacheItem, save: &mut bool) -> Result<Value, Throwable> {
        CallbackObject::of(&self.object).unwrap().invoke(item, save)
    }
}

/// `new ReverseContainer($container, new ServiceLocator([]))` of a
/// container with these services.
pub fn reverse(services: &[(&str, &Value)]) -> ReverseContainer {
    let container = Container::new(None);
    for (id, service) in services {
        container.set(id, Some((*service).clone())).unwrap();
    }
    ReverseContainer::new(container, Arc::new(ServiceLocator::new(Vec::new())), None)
}

/// The bus: the messages wait in the transport, or go to the handler.
pub struct Bus {
    handler: Arc<EarlyExpirationHandler>,
    transport: Option<Mutex<Vec<EarlyExpirationMessage>>>,
    /// The results of other handlers.
    others: Vec<EarlyExpirationResult>,
    dispatched: AtomicUsize,
}

impl Bus {
    fn new(handler: Arc<EarlyExpirationHandler>, queued: bool) -> Self {
        Self {
            handler,
            transport: queued.then(Mutex::default),
            others: Vec::new(),
            dispatched: AtomicUsize::new(0),
        }
    }

    pub fn sync(handler: Arc<EarlyExpirationHandler>) -> Arc<Self> {
        Arc::new(Self::new(handler, false))
    }

    pub fn queued(handler: Arc<EarlyExpirationHandler>) -> Arc<Self> {
        Arc::new(Self::new(handler, true))
    }

    /// The bus with another handler that gives `result`.
    pub fn with_result(self: &Arc<Self>, result: EarlyExpirationResult) -> Arc<Self> {
        Arc::new(Self {
            others: vec![result],
            ..Self::new(self.handler.clone(), self.transport.is_some())
        })
    }

    /// `$transport->getSent()`.
    pub fn sent(&self) -> Vec<EarlyExpirationMessage> {
        self.transport
            .as_ref()
            .map_or_default(|sent| sent.lock().unwrap().clone())
    }

    /// How often `dispatch()` was called by the dispatcher.
    pub fn dispatched(&self) -> usize {
        self.dispatched.load(Ordering::SeqCst)
    }

    /// `$bus->dispatch($envelope->with(new ReceivedStamp('async')))`.
    pub fn receive(
        &self,
        message: &EarlyExpirationMessage,
    ) -> Result<EarlyExpirationEnvelope, Throwable> {
        let mut results = self.others.clone();
        results.extend(self.handler.invoke(message)?);
        Ok(EarlyExpirationEnvelope {
            handled: true,
            results,
        })
    }
}

impl EarlyExpirationBus for Bus {
    fn dispatch(
        &self,
        message: EarlyExpirationMessage,
    ) -> Result<EarlyExpirationEnvelope, Throwable> {
        self.dispatched.fetch_add(1, Ordering::SeqCst);
        if let Some(transport) = &self.transport {
            transport.lock().unwrap().push(message);
            return Ok(EarlyExpirationEnvelope::default());
        }
        self.receive(&message)
    }
}

/// The callable of the running `get()`.
pub type Callable = Arc<Mutex<Option<Value>>>;

pub fn current_callable() -> Callable {
    Arc::default()
}

/// The wrapper that runs `dispatcher` for `pool`, the container's value.
pub fn wrapper(
    dispatcher: EarlyExpirationDispatcher,
    pool: Value,
    current: &Callable,
) -> CallbackWrapper {
    let current = current.clone();
    Arc::new(move |callback, item, save, context| {
        let callable = current.lock().unwrap().clone();
        dispatcher.invoke(callback, callable.as_ref(), item, save, &pool, context)
    })
}

/// A pool that takes a callback wrapper.
pub trait Pool {
    /// `$pool->setCallbackWrapper($dispatcher)`.
    fn wrap_with(&self, dispatcher: EarlyExpirationDispatcher, pool: Value, current: &Callable);
}

impl Pool for FilesystemAdapter {
    fn wrap_with(&self, dispatcher: EarlyExpirationDispatcher, pool: Value, current: &Callable) {
        self.set_callback_wrapper(Some(wrapper(dispatcher, pool, current)));
    }
}

impl Pool for ChainAdapter {
    fn wrap_with(&self, dispatcher: EarlyExpirationDispatcher, pool: Value, current: &Callable) {
        self.set_callback_wrapper(Some(wrapper(dispatcher, pool, current)));
    }
}

/// `$pool->get($key, $callback, $beta)` with the computation, `form` the
/// callable it is given as.
pub fn get(
    pool: &dyn CacheInterface<Item = CacheItem>,
    current: &Callable,
    key: &[u8],
    computation: &Computation,
    form: &Value,
    beta: Option<f64>,
) -> Value {
    *current.lock().unwrap() = Some(form.clone());
    let mut metadata = PhpArray::new();
    let value = pool
        .get(
            key,
            &mut |item, save| computation.invoke(item, save),
            beta,
            &mut metadata,
        )
        .unwrap();
    *current.lock().unwrap() = None;
    value
}
