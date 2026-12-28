//! Port of Symfony\Component\Cache\Messenger\EarlyExpirationMessage.php:
//! the item to compute again (its value cleared), the id of its pool and
//! its callback as service ids, which a `ReverseContainer` gives back.
//!
//! A callable is a PHP value: a function name, `[$objectOrClass, $method]`,
//! an invokable object or a closure. A closure made from a callable
//! (`$object->method(...)`, `Class::method(...)`, `strlen(...)`) is the
//! DI crate's [`Closure`] with its callable; any other closure is
//! anonymous.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Messenger/EarlyExpirationMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use psr_cache::CacheItemInterface;
use symfony_dependency_injection::ReverseContainer;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::Result;

use crate::cache_item::CacheItem;

/// `$this->callback`: `string|string[]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageCallback {
    /// A function name, or `'@'.$id` of an invokable service.
    Function(String),
    /// `[$classOrServiceRef, $method]`; a service is `'@'.$id`.
    Method(String, String),
}

impl MessageCallback {
    /// The callback as PHP has it.
    pub fn to_value(&self) -> Value {
        match self {
            Self::Function(name) => Value::from(name.as_str()),
            Self::Method(target, method) => Value::Array(PhpArray::list([
                Value::from(target.as_str()),
                Value::from(method.as_str()),
            ])),
        }
    }
}

/// `EarlyExpirationMessage`.
#[derive(Debug, Clone)]
pub struct EarlyExpirationMessage {
    item: CacheItem,
    pool: String,
    callback: MessageCallback,
    /// The identity of the message's item.
    identity: Arc<()>,
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `[$a, $b]` of a callable array.
fn pair(array: &PhpArray) -> (Value, Value) {
    let first = array.get(&Key::Int(0)).cloned().unwrap_or(Value::Null);
    let second = array.get(&Key::Int(1)).cloned().unwrap_or(Value::Null);
    (first, second)
}

impl EarlyExpirationMessage {
    /// `EarlyExpirationMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Messenger\\EarlyExpirationMessage";

    /// `EarlyExpirationMessage::create($reverseContainer, $callback, $item,
    /// $pool)`: `None` when the callback is an object (or the object of a
    /// method) that is not a service. A pool that is not a service (where
    /// upstream's constructor throws a `TypeError` on `null`) gives `None`
    /// too. Where upstream unwraps the callback and the pool of a
    /// `ChainAdapter` or a `TraceableAdapter`, the caller gives the ones
    /// `get()` was called with.
    pub fn create(
        reverse_container: &ReverseContainer,
        callback: &Value,
        item: &CacheItem,
        pool: &Value,
    ) -> Option<Self> {
        let mut item = item.clone();
        item.set(Value::Null);

        let pool = reverse_container.get_id(pool)?;

        // a closure that is not anonymous: [$this ?? $class, $name], or
        // $name for a function
        let callback = match Closure::from_value(callback).and_then(Closure::callable) {
            Some(Value::String(name)) => {
                let name = name.to_string_lossy().into_owned();
                match name.split_once("::") {
                    Some((class, method)) => {
                        Value::Array(PhpArray::list([Value::from(class), Value::from(method)]))
                    }
                    None => Value::from(name),
                }
            }
            Some(callable) => callable.clone(),
            None => callback.clone(),
        };

        let callback = match &callback {
            Value::Object(_) => {
                MessageCallback::Function(format!("@{}", reverse_container.get_id(&callback)?))
            }
            Value::Array(array) => {
                let (target, method) = pair(array);
                if let Value::Object(_) = target {
                    let id = reverse_container.get_id(&target)?;
                    MessageCallback::Method(format!("@{id}"), text(&method))
                } else {
                    MessageCallback::Method(text(&target), text(&method))
                }
            }
            other => MessageCallback::Function(text(other)),
        };

        Some(Self {
            item,
            pool,
            callback,
            identity: Arc::new(()),
        })
    }

    /// The identity of `getItem()`, the same in a copy of the message.
    pub(crate) const fn identity(&self) -> &Arc<()> {
        &self.identity
    }

    /// `getItem()`.
    pub const fn get_item(&self) -> &CacheItem {
        &self.item
    }

    /// `getPool()`: the pool's service id.
    pub fn get_pool(&self) -> &str {
        &self.pool
    }

    /// `getCallback()`.
    pub const fn get_callback(&self) -> &MessageCallback {
        &self.callback
    }

    /// `findPool($reverseContainer)`.
    ///
    /// # Errors
    ///
    /// The container's error for a service it cannot give.
    pub fn find_pool(&self, reverse_container: &ReverseContainer) -> Result<Value> {
        reverse_container.get_service(&self.pool)
    }

    /// `findCallback($reverseContainer)`: the callable, with its services.
    ///
    /// # Errors
    ///
    /// The container's error for a service it cannot give.
    pub fn find_callback(&self, reverse_container: &ReverseContainer) -> Result<Value> {
        match &self.callback {
            MessageCallback::Function(name) => match name.strip_prefix('@') {
                Some(id) => reverse_container.get_service(id),
                None => Ok(Value::from(name.as_str())),
            },
            MessageCallback::Method(target, method) => {
                let target = match target.strip_prefix('@') {
                    Some(id) => reverse_container.get_service(id)?,
                    None => Value::from(target.as_str()),
                };
                Ok(Value::Array(PhpArray::list([
                    target,
                    Value::from(method.as_str()),
                ])))
            }
        }
    }
}

/// The key of a private property in an object's array.
fn private(name: &str) -> Key {
    Key::from_bytes(format!("\0{}\0{name}", EarlyExpirationMessage::CLASS).as_bytes())
}

impl PhpObject for EarlyExpirationMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        [
            ("item", Value::new_object(self.item.clone())),
            ("pool", Value::from(self.pool.as_str())),
            ("callback", self.callback.to_value()),
        ]
        .into_iter()
        .map(|(name, value)| (private(name), value))
        .collect()
    }
}

impl EarlyExpirationMessage {
    /// The message `unserialize()` rebuilds from the properties of a
    /// serialized one; its item is a [`CacheItem`].
    ///
    /// # Errors
    ///
    /// PHP's `Error` when the data has no value of the right type for a
    /// property.
    pub fn from_properties(properties: &PhpArray) -> std::result::Result<Self, Thrown> {
        let property = |name: &str| {
            properties
                .get(&private(name))
                .or_else(|| properties.get(&Key::from(name)))
        };
        let missing = |name: &str| {
            Thrown::new(
                "Error",
                format!(
                    "Typed property {}::${name} must not be accessed before initialization",
                    Self::CLASS
                ),
                0,
            )
        };
        let item = property("item")
            .and_then(Value::as_object)
            .and_then(|item| item.downcast_ref::<CacheItem>())
            .cloned()
            .ok_or_else(|| missing("item"))?;
        let pool = property("pool")
            .filter(|pool| pool.as_string().is_some())
            .map(text)
            .ok_or_else(|| missing("pool"))?;
        let callback = match property("callback") {
            Some(Value::Array(array)) => {
                let (target, method) = pair(array);
                MessageCallback::Method(text(&target), text(&method))
            }
            Some(name @ Value::String(_)) => MessageCallback::Function(text(name)),
            _ => return Err(missing("callback")),
        };
        Ok(Self {
            item,
            pool,
            callback,
            identity: Arc::new(()),
        })
    }
}
