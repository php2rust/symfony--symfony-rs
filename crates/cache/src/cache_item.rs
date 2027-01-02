//! `CacheItem`: the item every pool of the component makes, with its key,
//! value, hit flag, expiry, tags and metadata; `validateKey()` and the
//! warning `log()`.
//!
//! PHP's pools fill the item's protected properties through bound
//! closures; here they are crate-visible fields. The value wrapper of
//! `pack()`/`unpack()` belongs to the pools that store metadata beside a
//! value and comes with them.
//!
//! Upstream: symfony/cache CacheItem.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use psr_cache::{CacheItemInterface, Throwable, Ttl};
use psr_log::{LoggerInterface, context};
use symfony_cache_contracts::{ItemInterface, METADATA_EXPIRY, METADATA_TAGS, RESERVED_CHARACTERS};
use symfony_clock::PsrClockInterface;

use crate::exception::Exception;
use crate::proxy_adapter::InnerItem;
use crate::value_wrapper::{self, Packed, ValueWrapper};

/// A clock a pool and its items share (`?ClockInterface $clock`).
pub type SharedPsrClock = Arc<dyn PsrClockInterface>;

/// The `metadata` of a [`CacheItem`] and of its clones: one PHP object
/// that the pools and the caller hold.
#[derive(Debug, Clone, Default)]
pub(crate) struct SharedMetadata(Arc<Mutex<PhpArray>>);

impl SharedMetadata {
    /// A copy of the metadata.
    pub(crate) fn get(&self) -> PhpArray {
        self.lock().clone()
    }

    /// Replaces the metadata, for every clone of the item.
    pub(crate) fn set(&self, metadata: PhpArray) {
        *self.lock() = metadata;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, PhpArray> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl From<PhpArray> for SharedMetadata {
    fn from(metadata: PhpArray) -> Self {
        Self(Arc::new(Mutex::new(metadata)))
    }
}

/// `Symfony\Component\Cache\CacheItem`.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the fields of PHP's CacheItem"
)]
pub struct CacheItem {
    pub(crate) key: Vec<u8>,
    pub(crate) value: Value,
    pub(crate) is_hit: bool,
    /// The Unix time the item expires at; `None` is the pool's default.
    pub(crate) expiry: Option<f64>,
    /// `metadata`: shared by the clones of the item, as PHP's pools and
    /// the caller share one `CacheItem` object (`TagAwareAdapter::commit()`
    /// sets the metadata of the items it saves).
    pub(crate) metadata: SharedMetadata,
    pub(crate) new_metadata: PhpArray,
    pub(crate) is_taggable: bool,
    pub(crate) clock: Option<SharedPsrClock>,
    /// `innerItem`: the item of the pool a `ProxyAdapter` wraps, which
    /// the proxy saves again when this item comes back to it.
    pub(crate) inner_item: Option<Arc<dyn InnerItem>>,
    /// `poolHash`: the id of the pool `inner_item` comes from, and the
    /// namespace there.
    pub(crate) pool_hash: Option<PoolHash>,
}

/// `spl_object_id($pool).':'.$namespace`.
pub(crate) type PoolHash = (usize, Arc<[u8]>);

impl CacheItem {
    /// `expiresAfter(mixed $time)` with a PHP value: `null`, an int of
    /// seconds or a `DateInterval`, else upstream's
    /// `InvalidArgumentException`.
    pub fn expires_after_value(&mut self, time: &Value) -> Result<&mut Self, Throwable> {
        let ttl = match time {
            Value::Null => None,
            Value::Int(seconds) => Some(Ttl::Seconds(*seconds)),
            Value::Object(object) if object.downcast_ref::<DateInterval>().is_some() => object
                .downcast_ref::<DateInterval>()
                .copied()
                .map(Ttl::Interval),
            other => {
                return Err(Exception::invalid_argument(format!(
                    "Expiration date must be an integer, a DateInterval or null, \"{}\" given.",
                    other.debug_type()
                )));
            }
        };
        Ok(CacheItemInterface::expires_after(self, ttl))
    }

    /// `CacheItem::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\CacheItem";

    /// `new CacheItem()`: a miss with an empty key, not taggable.
    pub fn new() -> Self {
        Self::default()
    }

    /// A miss with the key, not taggable: what the tests make with
    /// reflection (`$r->setValue($item, 'foo')` on `key`).
    pub fn with_key(key: &[u8]) -> Self {
        Self {
            key: key.to_vec(),
            ..Self::default()
        }
    }

    /// The `expiry` property, which upstream's tests read with
    /// reflection: the Unix time the item expires at, `None` for the
    /// pool's default.
    pub const fn expiry(&self) -> Option<f64> {
        self.expiry
    }

    /// Sets the `expiry` property, as upstream's tests do by binding a
    /// closure to `CacheItem` (`0` there is `Some(0.0)`: no expiry).
    #[doc(hidden)]
    pub const fn set_expiry(&mut self, expiry: Option<f64>) {
        self.expiry = expiry;
    }

    /// The tags `tag()` added, as `newMetadata[METADATA_TAGS]` holds them
    /// (`$tag => $tag`).
    pub fn new_tags(&self) -> PhpArray {
        match self.new_metadata.get(&Key::from(METADATA_TAGS)) {
            Some(Value::Array(tags)) => tags.clone(),
            _ => PhpArray::new(),
        }
    }

    /// `CacheItem::validateKey($key)`: the key, or an
    /// `InvalidArgumentException` for a non-string, empty key or one with
    /// a reserved character.
    pub fn validate_key(key: &Value) -> Result<PhpString, Throwable> {
        let Value::String(key) = key else {
            return Err(Exception::invalid_argument(format!(
                "Cache key must be string, \"{}\" given.",
                key.debug_type()
            )));
        };
        Self::validate_key_bytes(key.as_bytes())?;
        Ok(key.clone())
    }

    /// `validateKey()` for a string key.
    pub fn validate_key_bytes(key: &[u8]) -> Result<(), Throwable> {
        if key.is_empty() {
            return Err(Exception::invalid_argument(
                "Cache key length must be greater than zero.",
            ));
        }
        if has_reserved(key) {
            return Err(Exception::invalid_argument(format!(
                "Cache key \"{}\" contains reserved characters \"{RESERVED_CHARACTERS}\".",
                String::from_utf8_lossy(key)
            )));
        }
        Ok(())
    }

    /// `CacheItem::log($logger, $message, $context)`: a warning to the
    /// logger, or without one an `E_USER_WARNING` (silenced with `@`, so
    /// only an error handler sees it) with the scalar context values put
    /// in the `{placeholders}`; returned here as the warning text.
    pub fn log(
        logger: Option<&dyn LoggerInterface>,
        message: &str,
        pairs: Vec<(&str, Value)>,
    ) -> Option<String> {
        if let Some(logger) = logger {
            logger.warning(message, context(pairs));
            return None;
        }
        let mut text = message.to_owned();
        for (k, v) in &pairs {
            if matches!(
                v,
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
            ) {
                let s = String::from_utf8_lossy(v.to_php_string().unwrap_or_default().as_bytes())
                    .into_owned();
                text = text.replace(&format!("{{{k}}}"), &s);
            }
        }
        Some(text)
    }

    /// `pack()`: the value, or a `ValueWrapper` (as the object a pool
    /// stores) with the new metadata and the expiry, merged with the
    /// metadata of a value that is a wrapper already.
    pub(crate) fn pack(&self) -> Value {
        if self.new_metadata.is_empty() {
            return self.value.clone();
        }
        let mut metadata = self.new_metadata.clone();
        if metadata.get(&Key::from(METADATA_EXPIRY)).is_none() {
            metadata.insert(
                METADATA_EXPIRY,
                self.expiry.map_or(Value::Null, Value::Float),
            );
        }
        let wrapper = match crate::marshaller::unpack(self.value.clone()) {
            Some(Packed::Wrapped(inner)) => {
                for (key, value) in inner.metadata.iter() {
                    if metadata.get(key).is_none() {
                        metadata.insert(key.clone(), value.clone());
                    }
                }
                ValueWrapper::new(inner.value, metadata)
            }
            _ => ValueWrapper::new(self.value.clone(), metadata),
        };
        crate::marshaller::pack(&Packed::Wrapped(wrapper))
    }

    /// `unpack()`: takes the value and metadata out of a `ValueWrapper`
    /// (or the array of a pool populated before Symfony 6.1); `false` when
    /// the value is neither.
    pub(crate) fn unpack(&mut self) -> bool {
        match crate::marshaller::unpack(self.value.clone()) {
            Some(Packed::Wrapped(wrapper)) => {
                self.value = wrapper.value;
                self.metadata = wrapper.metadata.into();
                true
            }
            _ => match value_wrapper::unpack_legacy(&self.value) {
                Some((value, metadata)) => {
                    self.value = value;
                    self.metadata = metadata.into();
                    true
                }
                None => false,
            },
        }
    }

    /// The current time as the item sees it: its clock, or
    /// `microtime(true)`.
    pub(crate) fn now(&self) -> f64 {
        now(self.clock.as_deref())
    }
}

/// The key of a protected property in an object's array.
fn protected(name: &str) -> Key {
    Key::from_bytes(format!("\0*\0{name}").as_bytes())
}

/// The item as a PHP value, which `serialize()` writes in a message. Its
/// `innerItem` (with its `poolHash`) and its `clock` are `null`: they are
/// objects of the process that made the item.
impl PhpObject for CacheItem {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let key = PhpString::from(self.key.clone());
        [
            ("key", Value::String(key)),
            ("value", self.value.clone()),
            ("isHit", Value::Bool(self.is_hit)),
            ("expiry", self.expiry.map_or(Value::Null, Value::Float)),
            ("metadata", Value::Array(self.metadata.get())),
            ("newMetadata", Value::Array(self.new_metadata.clone())),
            ("innerItem", Value::Null),
            ("poolHash", Value::Null),
            ("isTaggable", Value::Bool(self.is_taggable)),
            ("clock", Value::Null),
        ]
        .into_iter()
        .map(|(name, value)| (protected(name), value))
        .collect()
    }
}

impl CacheItem {
    /// The item `unserialize()` rebuilds from the properties of a
    /// serialized one.
    ///
    /// # Errors
    ///
    /// PHP's `Error` when the data has no `key`.
    pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let property = |name: &str| {
            properties
                .get(&protected(name))
                .or_else(|| properties.get(&Key::from(name)))
        };
        let array = |name: &str| {
            property(name)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let Some(key) = property("key").and_then(Value::to_php_string) else {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Typed property {}::$key must not be accessed before initialization",
                    Self::CLASS
                ),
                0,
            ));
        };
        Ok(Self {
            key: key.as_bytes().to_vec(),
            value: property("value").cloned().unwrap_or_default(),
            is_hit: property("isHit").is_some_and(Value::is_truthy),
            expiry: property("expiry")
                .filter(|expiry| !expiry.is_null())
                .map(php2rs_compatibility_tools::value::ops::to_float),
            metadata: SharedMetadata::from(array("metadata")),
            new_metadata: array("newMetadata"),
            is_taggable: property("isTaggable").is_some_and(Value::is_truthy),
            ..Self::default()
        })
    }
}

/// `$clock?->now()->format('U.u') ?? microtime(true)`.
pub(crate) fn now(clock: Option<&dyn PsrClockInterface>) -> f64 {
    clock.map_or_else(microtime, |c| timestamp(&c.now()))
}

/// `microtime(true)` (php-value's clock, which a test can mock as
/// phpunit-bridge's `ClockMock` does).
pub(crate) fn microtime() -> f64 {
    php2rs_compatibility_tools::value::clock::microtime()
}

/// `\DateTimeImmutable::createFromFormat('U.u', \sprintf('%.6F',
/// $expiry))`: the date an expiry stands for, to the microsecond.
pub(crate) fn expiry_date(expiry: f64) -> Option<DateTimeImmutable> {
    DateTimeImmutable::create_from_format("U.u", &format!("{expiry:.6}"), None).ok()
}

/// `(float) $date->format('U.u')`.
fn timestamp(date: &DateTimeImmutable) -> f64 {
    date.format("U.u").parse().unwrap_or(0.0)
}

/// `DateTimeImmutable::createFromFormat('U', 0)->add($interval)->format('U.u')`:
/// the interval's length in seconds, counted from the Unix epoch in UTC
/// (where adding months never overflows a day of the month). An inverted
/// interval is subtracted.
#[expect(
    clippy::cast_precision_loss,
    reason = "format('U.u') is read as a float"
)]
pub fn interval_seconds(interval: &DateInterval) -> f64 {
    let sign = if interval.invert { -1 } else { 1 };
    let months = sign * interval.m;
    let year = 1970 + sign * interval.y + months.div_euclid(12);
    let month = months.rem_euclid(12) + 1;
    let days = days_from_civil(year, month) + sign * interval.d;
    let seconds = days * 86_400 + sign * (interval.h * 3_600 + interval.i * 60 + interval.s);
    let micros = seconds * 1_000_000 + sign * interval.microsecond;
    micros.div_euclid(1_000_000) as f64 + micros.rem_euclid(1_000_000) as f64 / 1e6
}

/// Days from 1970-01-01 to the first day of `month` in `year` (proleptic
/// Gregorian).
fn days_from_civil(year: i64, month: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn has_reserved(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .any(|b| RESERVED_CHARACTERS.as_bytes().contains(b))
}

impl CacheItemInterface for CacheItem {
    fn get_key(&self) -> &[u8] {
        &self.key
    }

    fn get(&self) -> Value {
        self.value.clone()
    }

    fn is_hit(&self) -> bool {
        self.is_hit
    }

    fn set(&mut self, value: Value) -> &mut Self {
        self.value = value;
        self
    }

    fn expires_at(&mut self, expiration: Option<&DateTimeImmutable>) -> &mut Self {
        self.expiry = expiration.map(timestamp);
        self
    }

    #[expect(clippy::cast_precision_loss, reason = "PHP adds an int to a float")]
    fn expires_after(&mut self, time: Option<Ttl>) -> &mut Self {
        self.expiry = match time {
            None => None,
            Some(Ttl::Interval(interval)) => Some(self.now() + interval_seconds(&interval)),
            Some(Ttl::Seconds(seconds)) => Some(seconds as f64 + self.now()),
        };
        self
    }
}

impl ItemInterface for CacheItem {
    fn tag(&mut self, tags: &Value) -> Result<&mut Self, Throwable> {
        if !self.is_taggable {
            return Err(Exception::logic(format!(
                "Cache item \"{}\" comes from a non tag-aware pool: you cannot tag it.",
                String::from_utf8_lossy(&self.key)
            )));
        }
        let list: Vec<Value> = match tags {
            Value::Array(array) => array.iter().map(|(_, v)| v.clone()).collect(),
            Value::Object(object) if object.instance_of("Traversable") => match object.traverse() {
                Some(Ok(pairs)) => pairs.into_iter().map(|(_, v)| v).collect(),
                Some(Err(thrown)) => {
                    return Err(Throwable::from(
                        Box::new(thrown) as Box<dyn std::error::Error + Send + Sync>
                    ));
                }
                None => Vec::new(),
            },
            other => vec![other.clone()],
        };
        for tag in list {
            let tag = match &tag {
                Value::String(s) => s.clone(),
                Value::Object(o) if o.is_stringable() => o.to_php_string().unwrap_or_default(),
                other => {
                    return Err(Exception::invalid_argument(format!(
                        "Cache tag must be string or object that implements __toString(), \"{}\" given.",
                        other.debug_type()
                    )));
                }
            };
            let key = Key::from_bytes(tag.as_bytes());
            let mut new_tags = self.new_tags();
            if new_tags.get(&key).is_some() {
                continue;
            }
            if tag.as_bytes().is_empty() {
                return Err(Exception::invalid_argument(
                    "Cache tag length must be greater than zero.",
                ));
            }
            if has_reserved(tag.as_bytes()) {
                return Err(Exception::invalid_argument(format!(
                    "Cache tag \"{}\" contains reserved characters \"{RESERVED_CHARACTERS}\".",
                    String::from_utf8_lossy(tag.as_bytes())
                )));
            }
            new_tags.insert(key, Value::String(tag));
            self.new_metadata
                .insert(METADATA_TAGS, Value::Array(new_tags));
        }
        Ok(self)
    }

    fn get_metadata(&self) -> PhpArray {
        self.metadata.get()
    }
}
