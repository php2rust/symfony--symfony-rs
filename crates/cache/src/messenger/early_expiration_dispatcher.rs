//! Port of Symfony\Component\Cache\Messenger\EarlyExpirationDispatcher.php:
//! a pool's callback wrapper that sends the computation of a fresh item to
//! a message bus, and computes a stale item (or one whose callback no
//! container can name) at once.
//!
//! The bus is an [`EarlyExpirationBus`] in place of Messenger's
//! `MessageBusInterface`: symfony-messenger reaches this crate through
//! symfony-property-access, so this crate cannot depend on it. The bus
//! gives the envelope's `HandledStamp`s ([`EarlyExpirationEnvelope`]).
//!
//! A Rust pool's callback is a closure; [`EarlyExpirationDispatcher::invoke`]
//! takes, beside it, the PHP callable it stands for (`None` for an
//! anonymous closure), which the message names. A pool that a container
//! made gets the dispatcher with [`EarlyExpirationDispatcher::into_callback_wrapper`],
//! and [`get`](super::get) calls such a pool with a PHP callable.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Messenger/EarlyExpirationDispatcher.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_cache::{CacheItemInterface, Throwable};
use psr_log::context as log_context;
use symfony_cache_contracts::Callback;
use symfony_dependency_injection::ReverseContainer;

use super::{EarlyExpirationMessage, EarlyExpirationResult};
use crate::cache_item::CacheItem;
use crate::contracts_trait::{CallbackWrapper, WrapperContext};

/// The envelope a bus gives back.
#[derive(Debug, Clone, Default)]
pub struct EarlyExpirationEnvelope {
    /// Whether it carries a `HandledStamp` (a handler ran at once).
    pub handled: bool,
    /// The results of its `HandledStamp`s that are an
    /// `EarlyExpirationResult`.
    pub results: Vec<EarlyExpirationResult>,
}

/// `MessageBusInterface::dispatch()` for an [`EarlyExpirationMessage`].
pub trait EarlyExpirationBus: Send + Sync {
    /// `dispatch($message)`.
    ///
    /// # Errors
    ///
    /// What the bus throws.
    fn dispatch(
        &self,
        message: EarlyExpirationMessage,
    ) -> Result<EarlyExpirationEnvelope, Throwable>;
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

    /// The dispatcher as what `setCallbackWrapper()` takes: the callable
    /// and the pool are those of the [`get`](super::get) that runs.
    #[must_use]
    pub fn into_callback_wrapper(self) -> CallbackWrapper {
        Arc::new(move |callback, item, save, context| {
            let call = super::value_call::take();
            let none = Value::Null;
            let (callable, pool) = match &call {
                Some((callable, pool)) => (Some(callable), pool),
                None => (None, &none),
            };
            self.invoke(callback, callable, item, save, pool, context)
        })
    }

    /// `__invoke($callback, $item, $save, $pool, $setMetadata, $logger,
    /// $beta)`:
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
        context: &mut WrapperContext<'_>,
    ) -> Result<Value, Throwable> {
        let message = if item.is_hit() {
            callable.and_then(|callable| {
                EarlyExpirationMessage::create(&self.reverse_container, callable, item, pool)
            })
        } else {
            None
        };
        let Some(message) = message else {
            // The item is stale or the callback or pool cannot be reversed: we must compute the value now
            if let Some(logger) = context.logger {
                let reason = if item.is_hit() {
                    "callback or pool cannot be reversed"
                } else {
                    "item is stale"
                };
                logger.info(
                    &format!("Computing item \"{{key}}\" online: {reason}"),
                    log_context([("key", String::from_utf8_lossy(item.get_key()).into_owned())]),
                );
            }
            return match &self.callback_wrapper {
                Some(wrapper) => wrapper(callback, item, save, context),
                None => callback(item, save),
            };
        };

        let identity = message.identity().clone();
        let envelope = self.bus.dispatch(message)?;

        if let Some(logger) = context.logger {
            let key = String::from_utf8_lossy(item.get_key()).into_owned();
            if envelope.handled {
                logger.info(
                    "Item \"{key}\" was computed online",
                    log_context([("key", key)]),
                );
            } else {
                logger.info(
                    "Item \"{key}\" sent for recomputation",
                    log_context([("key", key)]),
                );
            }
        }

        // The item's value is not stale, no need to write it to the backend
        *save = false;
        // The handler owns saving through the entire chain, including the decision not to save.
        // Early recomputation may have cleared the item's expiry: do not backfill earlier adapters with the old value.
        if let Some(chain) = context.chain {
            chain.cancel_save();
        }

        Ok(envelope
            .results
            .iter()
            .find(|result| result.is_of(&identity))
            .map_or_else(|| item.get(), |result| result.item.get()))
    }
}
