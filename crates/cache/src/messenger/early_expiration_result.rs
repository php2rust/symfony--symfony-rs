//! Port of Symfony\Component\Cache\Messenger\EarlyExpirationResult.php:
//! what [`EarlyExpirationHandler`](super::EarlyExpirationHandler) gives
//! for a message it handled: the computed item. Upstream compares the
//! result's item with the message's by identity; here the result keeps the
//! identity of its message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Messenger/EarlyExpirationResult.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use super::EarlyExpirationMessage;
use crate::cache_item::CacheItem;

/// `EarlyExpirationResult`.
#[derive(Debug, Clone)]
pub struct EarlyExpirationResult {
    /// `$this->item`.
    pub item: CacheItem,
    message: Option<Arc<()>>,
}

impl EarlyExpirationResult {
    /// `EarlyExpirationResult::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Messenger\\EarlyExpirationResult";

    /// `new EarlyExpirationResult($item)` with the item of no message.
    pub const fn new(item: CacheItem) -> Self {
        Self {
            item,
            message: None,
        }
    }

    /// `new EarlyExpirationResult($message->getItem())`, once `item` is
    /// computed.
    pub(crate) fn of(message: &EarlyExpirationMessage, item: CacheItem) -> Self {
        Self {
            item,
            message: Some(message.identity().clone()),
        }
    }

    /// `$message->getItem() === $this->item`, for the message `identity`
    /// names.
    pub(crate) fn is_of(&self, identity: &Arc<()>) -> bool {
        self.message
            .as_ref()
            .is_some_and(|message| Arc::ptr_eq(message, identity))
    }
}

impl PhpObject for EarlyExpirationResult {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        std::iter::once((
            php2rs_compatibility_tools::value::Key::from("item"),
            Value::new_object(self.item.clone()),
        ))
        .collect()
    }
}
