//! Port of Symfony\Component\Cache\Traits\ContractsTrait.php: `get()` for
//! the pools that use the trait ([`AbstractAdapter`](crate::AbstractAdapter)
//! and [`TagAwareAdapter`](crate::TagAwareAdapter)). A recursive `get()` of
//! a key being computed is neither wrapped nor saved; a computed item that
//! expires gets its expiry and computation time as metadata. The callback
//! is called directly, as upstream does on the command line, where no
//! `LockRegistry` wraps it, unless the pool was given a [`CallbackWrapper`]
//! (`setCallbackWrapper()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/ContractsTrait.php Internal/ChainAdapterCallback.php

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use psr_cache::{CacheItemPoolInterface, Throwable};
use psr_log::LoggerInterface;
use symfony_cache_contracts::{
    Callback, METADATA_CTIME, METADATA_EXPIRY, METADATA_SAVE_FAILED, METADATA_TAGS,
};

use crate::cache_item::{CacheItem, microtime};
use crate::exception::Exception;
use crate::lock_registry::SetMetadata;

/// `setCallbackWrapper($callbackWrapper)`'s callable: called in place of
/// the callback of `get()` with the callback, the item, the `save` flag
/// and the rest of upstream's arguments ([`WrapperContext`]). The pool,
/// which upstream passes too, is the one the wrapper was given to (the
/// last pool of a [`ChainAdapter`](crate::ChainAdapter)).
pub type CallbackWrapper = Arc<
    dyn Fn(
            &mut Callback<'_, CacheItem>,
            &mut CacheItem,
            &mut bool,
            &mut WrapperContext<'_>,
        ) -> Result<Value, Throwable>
        + Send
        + Sync,
>;

/// A pool's callback wrapper as a PHP value: what `setCallbackWrapper()`
/// takes and gives back when a container calls it.
#[derive(Clone)]
pub struct CallbackWrapperObject {
    class: String,
    wrapper: Option<CallbackWrapper>,
}

impl std::fmt::Debug for CallbackWrapperObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CallbackWrapperObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl CallbackWrapperObject {
    /// The wrapper as an object of `class`; `None` is the wrapper of a
    /// pool that was given none, which calls the callback directly.
    pub fn value(class: impl Into<String>, wrapper: Option<CallbackWrapper>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            wrapper,
        })
    }

    /// The wrapper a `?callable` argument is: `null` and the wrapper of a
    /// pool that was given none are `None`.
    ///
    /// # Errors
    ///
    /// A `TypeError` for another value: a PHP callable cannot take the
    /// item and `$save` by reference here.
    pub fn wrapper_of(method: &str, value: &Value) -> Result<Option<CallbackWrapper>, Thrown> {
        if value.is_null() {
            return Ok(None);
        }
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| object.wrapper.clone())
            .ok_or_else(|| {
                Thrown::new(
                    "TypeError",
                    format!(
                        "{method}(): Argument #1 ($callbackWrapper) must be of type ?callable, {} given",
                        value.debug_type()
                    ),
                    0,
                )
            })
    }
}

impl PhpObject for CallbackWrapperObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }
}

/// `$pool->setCallbackWrapper(...$arguments)` on a pool of `class` that is
/// a PHP object: `set` gives the pool its wrapper and returns the previous
/// one.
pub(crate) fn call_set_callback_wrapper(
    class: &str,
    arguments: &[Value],
    set: impl FnOnce(Option<CallbackWrapper>) -> Option<CallbackWrapper>,
) -> Result<Value, Thrown> {
    let wrapper = CallbackWrapperObject::wrapper_of(
        &format!("{class}::setCallbackWrapper"),
        arguments.first().unwrap_or(&Value::Null),
    )?;
    Ok(CallbackWrapperObject::value("Closure", set(wrapper)))
}

/// What a [`CallbackWrapper`] gets beside the callback and the item.
pub struct WrapperContext<'a> {
    /// `$setMetadata`: a wrapper that saves the item itself calls it with
    /// `None` before the save, to add the expiry and the computation time to
    /// the item, then with the result of `save()`, and sets `$save` to
    /// `false`.
    pub set_metadata: &'a mut SetMetadata<'a>,
    /// `$logger`.
    pub logger: Option<&'a dyn LoggerInterface>,
    /// `$beta`.
    pub beta: Option<f64>,
    /// `ChainAdapterCallback::fromCallable($callback)`: the chain whose
    /// `get()` runs the callback.
    pub chain: Option<&'a ChainAdapterCallback>,
}

impl std::fmt::Debug for WrapperContext<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WrapperContext")
            .field("beta", &self.beta)
            .field("chain", &self.chain)
            .finish_non_exhaustive()
    }
}

/// `Internal\ChainAdapterCallback`: whether the chain saves the computed
/// value to its pools. Its `$callback` and `$pool` are what a Rust wrapper
/// is written with.
#[derive(Debug)]
pub struct ChainAdapterCallback {
    save: Cell<bool>,
    item: RefCell<Option<CacheItem>>,
}

impl ChainAdapterCallback {
    pub(crate) const fn new() -> Self {
        Self {
            save: Cell::new(true),
            item: RefCell::new(None),
        }
    }

    /// `$this->save`.
    pub const fn save(&self) -> bool {
        self.save.get()
    }

    /// `$this->item`: the item that the callback computed.
    pub fn item(&self) -> Option<CacheItem> {
        self.item.borrow().clone()
    }

    pub(crate) fn set_item(&self, item: &CacheItem) {
        *self.item.borrow_mut() = Some(item.clone());
    }

    pub(crate) fn set_save(&self, save: bool) {
        self.save.set(save);
    }

    /// `cancelSave()`: the chain does not save the value to its other
    /// pools.
    pub fn cancel_save(&self) {
        self.save.set(false);
    }
}

/// The wrapper of a `get()`, and the chain that runs it.
#[derive(Clone, Copy)]
pub(crate) struct Wrapping<'a> {
    pub wrapper: &'a CallbackWrapper,
    pub chain: Option<&'a ChainAdapterCallback>,
}

/// What `$setMetadata` did to `$metadata`.
pub(crate) enum MetadataChange {
    Set { expiry: f64, ctime: i64 },
    Unset,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$setMetadata($item, $startTime, $metadata)`.
pub(crate) fn set_metadata(item: &mut CacheItem, start_time: f64) -> MetadataChange {
    let end_time = microtime();
    match item.expiry {
        Some(expiry) if expiry > end_time => {
            #[expect(clippy::cast_possible_truncation, reason = "PHP's (int) ceil()")]
            let ctime = (1000.0 * (end_time - start_time)).ceil() as i64;
            item.new_metadata
                .insert(METADATA_EXPIRY, Value::Float(expiry));
            item.new_metadata.insert(METADATA_CTIME, Value::Int(ctime));
            MetadataChange::Set { expiry, ctime }
        }
        _ => MetadataChange::Unset,
    }
}

/// `ContractsTrait::doGet($pool, $key, $callback, $beta, &$metadata)`.
/// `class` is `static::class`, `computing` is `$this->computing`,
/// `wrapping` is `$this->callbackWrapper` (`None`: the callback is called
/// directly).
#[expect(
    clippy::too_many_arguments,
    reason = "the pool's state that the trait reads, then get()'s arguments"
)]
pub(crate) fn do_get<P>(
    pool: &P,
    class: &str,
    computing: &Mutex<HashSet<Vec<u8>>>,
    logger: Option<&dyn LoggerInterface>,
    key: &[u8],
    callback: &mut Callback<'_, CacheItem>,
    beta: Option<f64>,
    metadata: &mut PhpArray,
    wrapping: Option<Wrapping<'_>>,
) -> Result<Value, Throwable>
where
    P: CacheItemPoolInterface<Item = CacheItem> + ?Sized,
{
    let beta = beta.unwrap_or(1.0);
    if 0.0 > beta {
        return Err(Exception::invalid_argument(
            symfony_cache_contracts::invalid_beta_message(class, beta),
        ));
    }
    let mut change = None;
    let save_failed = Cell::new(false);
    let mut wrapped = |item: &mut CacheItem, save: &mut bool| -> Result<Value, Throwable> {
        // don't wrap nor save recursive calls
        if lock(computing).contains(key) {
            let value = callback(item, save)?;
            *save = false;
            return Ok(value);
        }
        lock(computing).insert(key.to_vec());
        let start_time = microtime();
        let result = match wrapping {
            Some(Wrapping { wrapper, chain }) => wrapper(
                callback,
                item,
                save,
                &mut WrapperContext {
                    set_metadata: &mut |item, saved| match saved {
                        None => {
                            set_metadata(item, start_time);
                        }
                        Some(saved) => save_failed.set(save_failed.get() || !saved),
                    },
                    logger,
                    beta: Some(beta),
                    chain,
                },
            ),
            None => callback(item, save),
        };
        lock(computing).remove(key);
        let value = result?;
        change = Some(set_metadata(item, start_time));
        Ok(value)
    };
    let value = symfony_cache_contracts::do_get(
        pool,
        class,
        key,
        &mut wrapped,
        Some(beta),
        metadata,
        logger,
    )?;
    match change {
        Some(MetadataChange::Set { expiry, ctime }) => {
            metadata.insert(METADATA_EXPIRY, Value::Float(expiry));
            metadata.insert(METADATA_CTIME, Value::Int(ctime));
        }
        Some(MetadataChange::Unset) => {
            for name in [METADATA_EXPIRY, METADATA_CTIME, METADATA_TAGS] {
                metadata.remove(&Key::from(name));
            }
        }
        None => {}
    }
    if save_failed.get() || metadata.remove(&Key::from(METADATA_SAVE_FAILED)).is_some() {
        metadata.insert(METADATA_SAVE_FAILED, Value::Bool(true));
    }
    Ok(value)
}
