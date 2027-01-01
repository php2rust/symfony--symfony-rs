//! The methods of `CacheItemPoolInterface`, `CacheInterface` and
//! `NamespacedPoolInterface` on a pool that is a PHP object (a container
//! service), and the items such a call gives: code translated from PHP calls
//! them by name.
//!
//! `get()` cannot give its caller the metadata (`&$metadata`), and a
//! callback cannot change `&$save`: a PHP value is not a reference here.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value, ops};
use psr_cache::{CacheItemInterface, Throwable};
use symfony_cache_contracts::ItemInterface;

use crate::abstract_adapter::to_thrown;
use crate::adapter::{AdapterInterface, AdapterObject};
use crate::cache_item::CacheItem;

/// The methods [`call_contract_method`] calls by name on every pool.
pub(crate) const CONTRACT_METHODS: [&str; 6] = [
    "delete",
    "get",
    "getItem",
    "getItems",
    "save",
    "saveDeferred",
];

/// The interfaces of a [`CacheItem`].
const ITEM_TYPES: [&str; 2] = [
    "Symfony\\Contracts\\Cache\\ItemInterface",
    "Psr\\Cache\\CacheItemInterface",
];

/// `$pool->$name(...$arguments)` for a method of the cache contracts that
/// reads or writes items; `None` for another method, and for `get()` and
/// `delete()` of a pool that is no `CacheInterface`.
pub(crate) fn call_contract_method(
    pool: &dyn AdapterInterface,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    let key = || arguments.first().map_or_else(Vec::new, bytes);
    Some(match name.to_ascii_lowercase().as_str() {
        "get" => get(pool, &key(), arguments)?,
        "delete" => pool
            .as_cache()?
            .delete(&key())
            .map(Value::Bool)
            .map_err(|e| to_thrown(&e)),
        "getitem" => pool
            .get_item(&key())
            .map(CacheItemObject::value)
            .map_err(|e| to_thrown(&e)),
        "getitems" => get_items(pool, arguments.first()),
        "save" => Ok(Value::Bool(
            item_of(arguments.first()).is_some_and(|item| pool.save(&item)),
        )),
        "savedeferred" => Ok(Value::Bool(
            item_of(arguments.first()).is_some_and(|item| pool.save_deferred(&item)),
        )),
        "withsubnamespace" => pool
            .with_sub_namespace_pool(&key())?
            .map(|pool| Value::new_object(AdapterObject::new(pool)))
            .map_err(|e| to_thrown(&e)),
        _ => return None,
    })
}

/// `$pool->invalidateTags($tags)`.
pub(crate) fn call_invalidate_tags(
    pool: &(impl crate::TagAwareAdapterInterface + ?Sized),
    tags: Option<&Value>,
) -> Result<Value, Thrown> {
    let tags: Vec<Vec<u8>> = tags
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |tags| tags.values().map(bytes).collect());
    let tags: Vec<&[u8]> = tags.iter().map(Vec::as_slice).collect();
    pool.invalidate_tags(&tags)
        .map(Value::Bool)
        .map_err(|e| to_thrown(&e))
}

fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |text| text.as_bytes().to_vec())
}

/// `$pool->get($key, $callback, $beta)`.
fn get(
    pool: &dyn AdapterInterface,
    key: &[u8],
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    let cache = pool.as_cache()?;
    let given = arguments.get(1).unwrap_or(&Value::Null);
    let Some(callback) = given.as_object().filter(|callback| {
        callback
            .methods()
            .iter()
            .any(|method| method.eq_ignore_ascii_case("__invoke"))
            || callback.class() == "Closure"
    }) else {
        return Some(Err(Thrown::new(
            "TypeError",
            format!(
                "{}::get(): Argument #2 ($callback) must be of type callable, {} given",
                pool.debug_type(),
                given.debug_type()
            ),
            0,
        )));
    };
    let beta = arguments
        .get(2)
        .filter(|beta| !beta.is_null())
        .map(ops::to_float);
    let result = cache.get(
        key,
        &mut |item, save| compute(callback, item, *save),
        beta,
        &mut PhpArray::new(),
    );
    Some(result.map_err(|e| to_thrown(&e)))
}

/// `$callback($item, $save)`: the item keeps what the callback changed.
fn compute(callback: &Object, item: &mut CacheItem, save: bool) -> Result<Value, Throwable> {
    let object = CacheItemObject::new(item.clone());
    let arguments = [Value::Object(Arc::clone(&object) as _), Value::Bool(save)];
    let result = callback
        .call_method("__invoke", &arguments)
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                "Object of type Closure is not callable",
                0,
            ))
        });
    *item = object.item();
    result.map_err(|thrown| Arc::new(thrown) as Throwable)
}

/// `$pool->getItems($keys)`: an iterator of the items by their key.
fn get_items(pool: &dyn AdapterInterface, keys: Option<&Value>) -> Result<Value, Thrown> {
    let keys: Vec<Vec<u8>> = keys
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |keys| keys.values().map(bytes).collect());
    let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let items = pool.get_items(&keys).map_err(|e| to_thrown(&e))?;
    let items: PhpArray = items
        .into_iter()
        .map(|item| {
            (
                Key::from_bytes(item.get_key()),
                CacheItemObject::value(item),
            )
        })
        .collect();
    Ok(Value::new_object(ArrayIterator::new(items)))
}

/// The item an argument is.
fn item_of(value: Option<&Value>) -> Option<CacheItem> {
    let object = value?.as_object()?;
    object
        .downcast_ref::<CacheItemObject>()
        .map(CacheItemObject::item)
        .or_else(|| object.downcast_ref::<CacheItem>().cloned())
}

/// A [`CacheItem`] as the PHP object a pool gives: its methods change it,
/// for everyone who holds the object.
pub struct CacheItemObject {
    item: Mutex<CacheItem>,
    this: Weak<Self>,
}

impl fmt::Debug for CacheItemObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CacheItemObject")
            .field(&*self.lock())
            .finish()
    }
}

impl CacheItemObject {
    /// `item` as a PHP object.
    pub fn new(item: CacheItem) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            item: Mutex::new(item),
            this: Weak::clone(this),
        })
    }

    /// `item` as a PHP value.
    pub fn value(item: CacheItem) -> Value {
        Value::Object(Self::new(item) as _)
    }

    /// The item as it is now.
    pub fn item(&self) -> CacheItem {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, CacheItem> {
        self.item.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this`.
    fn this(&self) -> Value {
        self.this
            .upgrade()
            .map_or(Value::Null, |this| Value::Object(this as _))
    }

    /// Changes the item and gives `$this`.
    fn change(
        &self,
        change: impl FnOnce(&mut CacheItem) -> Result<(), Throwable>,
    ) -> Result<Value, Thrown> {
        change(&mut self.lock()).map_err(|e| to_thrown(&e))?;
        Ok(self.this())
    }

    /// `expiresAt($expiration)`.
    fn expires_at(&self, expiration: &Value) -> Result<Value, Thrown> {
        let date = date_of(expiration);
        if date.is_none() && !expiration.is_null() {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "{}::expiresAt(): Argument #1 ($expiration) must be of type ?DateTimeInterface, {} given",
                    CacheItem::CLASS,
                    expiration.debug_type()
                ),
                0,
            ));
        }
        self.change(|item| {
            CacheItemInterface::expires_at(item, date.as_ref());
            Ok(())
        })
    }
}

impl PhpObject for CacheItemObject {
    fn class(&self) -> &str {
        CacheItem::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpObject::properties(&*self.lock())
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CacheItem::CLASS)
            || ITEM_TYPES.iter().any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "expiresAfter",
            "expiresAt",
            "get",
            "getKey",
            "getMetadata",
            "isHit",
            "set",
            "tag",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let first = arguments.first().unwrap_or(&Value::Null);
        Some(match name.to_ascii_lowercase().as_str() {
            "getkey" => Ok(Value::String(self.lock().get_key().to_vec().into())),
            "get" => Ok(self.lock().get()),
            "ishit" => Ok(Value::Bool(self.lock().is_hit())),
            "getmetadata" => Ok(Value::Array(self.lock().get_metadata())),
            "set" => self.change(|item| {
                item.set(first.clone());
                Ok(())
            }),
            "expiresat" => self.expires_at(first),
            "expiresafter" => self.change(|item| item.expires_after_value(first).map(|_| ())),
            "tag" => self.change(|item| item.tag(first).map(|_| ())),
            _ => return None,
        })
    }
}
