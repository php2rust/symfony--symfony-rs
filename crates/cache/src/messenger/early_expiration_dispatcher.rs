//! Port of Symfony\Component\Cache\Messenger\EarlyExpirationDispatcher.php:
//! a pool's callback wrapper that sends the computation of a fresh item to
//! a message bus, and computes a stale item (or one whose callback no
//! container can name) at once.
//!
//! The bus is an [`EarlyExpirationBus`] in place of Messenger's
//! `MessageBusInterface`: symfony-messenger reaches this crate through
//! symfony-property-access, so this crate cannot depend on it. The bus
//! says whether the envelope it gave back carries a `HandledStamp`.
//!
//! A Rust pool's callback is a closure; [`EarlyExpirationDispatcher::invoke`]
//! takes, beside it, the PHP callable it stands for (`None` for an
//! anonymous closure), which the message names.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Messenger/EarlyExpirationDispatcher.php

use std::sync::Arc;

use php_value::Value;
use psr_cache::{CacheItemInterface, Throwable};
use psr_log::{LoggerInterface, context};
use symfony_cache_contracts::Callback;
use symfony_dependency_injection::ReverseContainer;

use super::EarlyExpirationMessage;
use crate::cache_item::CacheItem;
use crate::contracts_trait::CallbackWrapper;

/// `MessageBusInterface::dispatch()` for an [`EarlyExpirationMessage`].
pub trait EarlyExpirationBus: Send + Sync {
    /// `dispatch($message)`: whether the envelope carries a `HandledStamp`
    /// (a handler ran at once).
    ///
    /// # Errors
    ///
    /// What the bus throws.
    fn dispatch(&self, message: EarlyExpirationMessage) -> Result<bool, Throwable>;
}

/// `EarlyExpirationDispatcher`.
pub struct EarlyExpirationDispatcher {
    bus: Arc<dyn EarlyExpirationBus>,
    reverse_container: ReverseContainer,
    callback_wrapper: Option<CallbackWrapper>,
}

impl std::fmt::Debug for EarlyExpirationDispatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EarlyExpirationDispatcher")
            .finish_non_exhaustive()
    }
}

impl EarlyExpirationDispatcher {
    /// `new EarlyExpirationDispatcher($bus, $reverseContainer,
    /// $callbackWrapper)`.
    #[must_use]
    pub fn new(
        bus: Arc<dyn EarlyExpirationBus>,
        reverse_container: ReverseContainer,
        callback_wrapper: Option<CallbackWrapper>,
    ) -> Self {
        Self {
            bus,
            reverse_container,
            callback_wrapper,
        }
    }

    /// `__invoke($callback, $item, $save, $pool, $setMetadata, $logger)`:
    /// `callable` is the PHP callable `callback` runs (`None` for an
    /// anonymous closure), `pool` the pool as a container value.
    ///
    /// # Errors
    ///
    /// What the callback or the bus throws.
    pub fn invoke(
        &self,
        callback: &mut Callback<'_, CacheItem>,
        callable: Option<&Value>,
        item: &mut CacheItem,
        save: &mut bool,
        pool: &Value,
        logger: Option<&dyn LoggerInterface>,
    ) -> Result<Value, Throwable> {
        let message = if item.is_hit() {
            callable.and_then(|callable| {
                EarlyExpirationMessage::create(&self.reverse_container, callable, item, pool)
            })
        } else {
            None
        };
        let Some(message) = message else {
            // The item is stale or the callback cannot be reversed: we must compute the value now
            if let Some(logger) = logger {
                let reason = if item.is_hit() {
                    "callback cannot be reversed"
                } else {
                    "item is stale"
                };
                logger.info(
                    &format!("Computing item \"{{key}}\" online: {reason}"),
                    context([("key", String::from_utf8_lossy(item.get_key()).into_owned())]),
                );
            }
            return match &self.callback_wrapper {
                Some(wrapper) => wrapper(callback, item, save),
                None => callback(item, save),
            };
        };

        let value = message.get_item().get();
        let handled = self.bus.dispatch(message)?;

        if let Some(logger) = logger {
            let key = String::from_utf8_lossy(item.get_key()).into_owned();
            if handled {
                logger.info(
                    "Item \"{key}\" was computed online",
                    context([("key", key)]),
                );
            } else {
                logger.info(
                    "Item \"{key}\" sent for recomputation",
                    context([("key", key)]),
                );
            }
        }

        // The item's value is not stale, no need to write it to the backend
        *save = false;

        Ok(if value.is_null() { item.get() } else { value })
    }
}
