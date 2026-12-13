//! Port of Symfony\Component\Cache\Messenger\EarlyExpirationHandler.php:
//! computes the item of an [`EarlyExpirationMessage`] with its callback
//! and saves it to its pool, skipping a message already processed (same
//! expiry and computation time) or expired.
//!
//! The pool is a container value that
//! [`pool_of`](crate::dependency_injection::pool_of) knows. The callback
//! is an invokable [`CallbackObject`] (or `[$it, '__invoke']`): the
//! computation services of a Rust program are written as such objects,
//! since the item and `$save` go to them by reference.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Messenger/EarlyExpirationHandler.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use indexmap::IndexMap;
use php_value::{Key, PhpArray, PhpObject, Value};
use psr_cache::{CacheItemInterface, Throwable};
use symfony_cache_contracts::{ItemInterface, METADATA_CTIME, METADATA_EXPIRY};
use symfony_dependency_injection::ReverseContainer;

use super::EarlyExpirationMessage;
use crate::cache_item::{CacheItem, microtime};
use crate::contracts_trait::set_metadata;
use crate::exception::Exception;

/// What a computation service does: `__invoke(CacheItemInterface $item,
/// bool &$save): mixed`.
pub type ComputeFn =
    Arc<dyn Fn(&mut CacheItem, &mut bool) -> Result<Value, Throwable> + Send + Sync>;

/// An invokable computation service, as a container value.
#[derive(Clone)]
pub struct CallbackObject {
    class: String,
    compute: ComputeFn,
}

impl std::fmt::Debug for CallbackObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CallbackObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl CallbackObject {
    /// An object of `class` whose `__invoke()` is `compute`.
    pub fn new(class: impl Into<String>, compute: ComputeFn) -> Self {
        Self {
            class: class.into(),
            compute,
        }
    }

    /// `$this($item, $save)`.
    ///
    /// # Errors
    ///
    /// What the computation throws.
    pub fn invoke(&self, item: &mut CacheItem, save: &mut bool) -> Result<Value, Throwable> {
        (self.compute)(item, save)
    }

    /// The object a callable names: the object itself, or
    /// `[$object, '__invoke']`.
    #[must_use]
    pub fn of(callable: &Value) -> Option<&Self> {
        match callable {
            Value::Object(object) => object.downcast_ref::<Self>(),
            Value::Array(array) => {
                let method = array.get(&Key::Int(1))?.to_php_string()?;
                if !method.as_bytes().eq_ignore_ascii_case(b"__invoke") {
                    return None;
                }
                array.get(&Key::Int(0))?.as_object()?.downcast_ref::<Self>()
            }
            _ => None,
        }
    }
}

impl PhpObject for CallbackObject {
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

/// `$this->processedNonces[$pool]`: the keys of a pool, newest first,
/// with their `[$expiry, $ctime]`.
type Nonces = IndexMap<Vec<u8>, (f64, i64)>;

/// `EarlyExpirationHandler`.
pub struct EarlyExpirationHandler {
    reverse_container: ReverseContainer,
    processed_nonces: Mutex<HashMap<String, Nonces>>,
}

impl std::fmt::Debug for EarlyExpirationHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EarlyExpirationHandler")
            .finish_non_exhaustive()
    }
}

fn float(value: Option<&Value>) -> f64 {
    value.map_or(0.0, php_value::ops::to_float)
}

impl EarlyExpirationHandler {
    /// `new EarlyExpirationHandler($reverseContainer)`.
    #[must_use]
    pub fn new(reverse_container: ReverseContainer) -> Self {
        Self {
            reverse_container,
            processed_nonces: Mutex::new(HashMap::new()),
        }
    }

    /// Whether the message was processed already or its item expired;
    /// else it is noted as processed.
    fn skip(&self, message: &EarlyExpirationMessage) -> bool {
        let metadata = message.get_item().get_metadata();
        let expiry = float(metadata.get(&Key::from(METADATA_EXPIRY)));
        let ctime = metadata
            .get(&Key::from(METADATA_CTIME))
            .map_or(0, php_value::ops::to_int);
        if expiry == 0.0 || ctime == 0 {
            return false;
        }
        // skip duplicate or expired messages
        let nonce = (expiry, ctime);
        let key = message.get_item().get_key().to_vec();
        let mut processed = self
            .processed_nonces
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let nonces = processed.entry(message.get_pool().to_owned()).or_default();
        if nonces.get(&key) == Some(&nonce) {
            return true;
        }
        if microtime() >= expiry {
            return true;
        }
        // `[$key => $nonce] + $nonces`: first, and once.
        nonces.shift_remove(&key);
        nonces.shift_insert(0, key, nonce);
        if nonces.len() > 100 {
            nonces.pop();
        }
        false
    }

    /// `__invoke($message)`.
    ///
    /// # Errors
    ///
    /// The container's error for a missing service, a `LogicException`
    /// for a pool or callback this port cannot call, and what the
    /// computation throws.
    pub fn invoke(&self, message: &EarlyExpirationMessage) -> Result<(), Throwable> {
        if self.skip(message) {
            return Ok(());
        }
        let mut item = message.get_item().clone();

        let start_time = microtime();
        let pool = message
            .find_pool(&self.reverse_container)
            .map_err(|e| Exception::logic(e.to_string()))?;
        let pool = crate::dependency_injection::pool_of(&pool).ok_or_else(|| {
            Exception::logic(format!(
                "Service \"{}\" is not a cache pool made here.",
                message.get_pool()
            ))
        })?;
        let callback = message
            .find_callback(&self.reverse_container)
            .map_err(|e| Exception::logic(e.to_string()))?;
        let callback = CallbackObject::of(&callback).ok_or_else(|| {
            Exception::logic("The callback is not a computation service made here.")
        })?;
        let mut save = true;
        let value = callback.invoke(&mut item, &mut save)?;
        set_metadata(&mut item, start_time);
        item.set(value);
        pool.save(&item);
        Ok(())
    }
}
