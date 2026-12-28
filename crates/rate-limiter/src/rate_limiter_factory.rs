//! Port of Symfony\Component\RateLimiter\RateLimiterFactory.php.
//!
//! The options are resolved with symfony/options-resolver, as upstream
//! does; the normalized `interval` is a `DateInterval` object, `rate` a
//! [`Rate`] object and `anchor_at` a `DateTimeImmutable`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter RateLimiterFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::date::{DateError, DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use symfony_options_resolver::{
    Class, DefaultValue, Error as OptionsError, NestedClosure, OptionClosure, OptionsResolver,
};

use crate::exception::Error;
use crate::limiter_interface::LimiterInterface;
use crate::lock::LimiterLockFactory;
use crate::php;
use crate::policy::fixed_window_limiter::FixedWindowLimiter;
use crate::policy::no_limiter::NoLimiter;
use crate::policy::rate::Rate;
use crate::policy::sliding_window_limiter::SlidingWindowLimiter;
use crate::policy::token_bucket_limiter::TokenBucketLimiter;
use crate::rate_limiter_factory_interface::RateLimiterFactoryInterface;
use crate::storage::storage_interface::StorageInterface;

/// Creates the limiter its options describe, for each key.
pub struct RateLimiterFactory {
    config: PhpArray,
    storage: Arc<dyn StorageInterface>,
    lock_factory: Option<Arc<dyn LimiterLockFactory>>,
}

impl std::fmt::Debug for RateLimiterFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RateLimiterFactory")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

const PARSE_URL: &str = "https://php.net/datetime.formats#datetime.formats.relative";

impl RateLimiterFactory {
    /// `new RateLimiterFactory($config, $storage)`: resolves the options
    /// `id`, `policy`, `limit`, `interval`, `rate` (`amount`, `interval`)
    /// and `anchor_at`.
    pub fn new(config: &PhpArray, storage: Arc<dyn StorageInterface>) -> Result<Self, Error> {
        let options = OptionsResolver::new();
        Self::configure_options(&options).map_err(from_options)?;

        let config = options.resolve(config).map_err(from_options)?;
        Ok(Self {
            config,
            storage,
            lock_factory: None,
        })
    }

    /// The constructor's `$lockFactory`: each limiter gets a lock for its
    /// id.
    #[must_use]
    pub fn with_lock_factory(mut self, lock_factory: Option<Arc<dyn LimiterLockFactory>>) -> Self {
        self.lock_factory = lock_factory;
        self
    }

    /// The resolved options (upstream's private `$config`).
    pub fn config(&self) -> &PhpArray {
        &self.config
    }

    fn option(&self, name: &str) -> Value {
        self.config
            .get(&Key::from(name))
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn limit(&self, class: &str, parameter: &str) -> Result<i64, Error> {
        match self.option("limit") {
            Value::Int(limit) => Ok(limit),
            other => Err(type_error(class, 2, parameter, "int", &other)),
        }
    }

    fn interval(&self, class: &str) -> Result<DateInterval, Error> {
        let value = self.option("interval");
        match &value {
            Value::Object(o) => o
                .downcast_ref::<DateInterval>()
                .copied()
                .ok_or_else(|| type_error(class, 3, "interval", "DateInterval", &value)),
            _ => Err(type_error(class, 3, "interval", "DateInterval", &value)),
        }
    }

    fn configure_options(options: &OptionsResolver) -> Result<(), OptionsError> {
        let interval_normalizer =
            OptionClosure::new(|_options: &OptionsResolver, interval: Value| {
                normalize_interval(&interval)
            });

        options.define("id")?.required()?;
        options.define("policy")?.required()?.allowed_values(
            ["token_bucket", "fixed_window", "sliding_window", "no_limit"].map(Into::into),
        )?;

        options.define("limit")?.allowed_types(&["int"])?;
        options
            .define("interval")?
            .allowed_types(&["string", "DateInterval"])?
            .normalize(interval_normalizer.clone())?;
        let nested_normalizer = interval_normalizer;
        options
            .define("rate")?
            .options(NestedClosure::new(
                move |rate: &OptionsResolver, _parent| {
                    rate.define("amount")?.allowed_types(&["int"])?.default(1)?;
                    rate.define("interval")?
                        .allowed_types(&["string", "DateInterval"])?
                        .normalize(nested_normalizer.clone())?;
                    Ok(())
                },
            ))?
            .normalize(OptionClosure::new(|_options, value| normalize_rate(&value)))?;
        options
            .define("anchor_at")?
            .default(DefaultValue::Value(Value::Null))?
            .allowed_types(&["null", "string", "DateTimeInterface"])?
            .normalize(OptionClosure::new(|options, value| {
                normalize_anchor_at(options, &value)
            }))?;

        Ok(())
    }
}

impl RateLimiterFactoryInterface for RateLimiterFactory {
    fn create(&self, key: Option<&str>) -> Result<Arc<dyn LimiterInterface>, Error> {
        let policy = self.option("policy");
        let policy = policy.to_php_string().map_or_else(String::new, |p| {
            String::from_utf8_lossy(p.as_bytes()).into_owned()
        });
        if "no_limit" == policy {
            return Ok(Arc::new(NoLimiter));
        }

        let id_prefix = self.option("id").to_php_string().unwrap_or_default();
        let id = format!(
            "{}-{}",
            String::from_utf8_lossy(id_prefix.as_bytes()),
            key.unwrap_or_default()
        );

        let lock = self
            .lock_factory
            .as_ref()
            .map(|factory| factory.create_lock(&id));

        Ok(match policy.as_str() {
            "token_bucket" => {
                let class = TokenBucketLimiter::CLASS;
                let rate = match self.option("rate") {
                    Value::Object(o) => o.downcast_ref::<Rate>().cloned(),
                    _ => None,
                }
                .ok_or_else(|| type_error(class, 3, "rate", Rate::CLASS, &self.option("rate")))?;
                Arc::new(
                    TokenBucketLimiter::new(
                        &id,
                        self.limit(class, "maxBurst")?,
                        rate,
                        Arc::clone(&self.storage),
                    )
                    .with_lock(lock),
                )
            }
            "fixed_window" => {
                let class = FixedWindowLimiter::CLASS;
                Arc::new(
                    FixedWindowLimiter::new(
                        &id,
                        self.limit(class, "limit")?,
                        self.interval(class)?,
                        Arc::clone(&self.storage),
                        date_of(&self.option("anchor_at")),
                    )?
                    .with_lock(lock),
                )
            }
            "sliding_window" => {
                let class = SlidingWindowLimiter::CLASS;
                Arc::new(
                    SlidingWindowLimiter::new(
                        &id,
                        self.limit(class, "limit")?,
                        &self.interval(class)?,
                        Arc::clone(&self.storage),
                    )?
                    .with_lock(lock),
                )
            }
            other => {
                return Err(Error::Logic(format!(
                    "Limiter policy \"{other}\" does not exists, it must be either \"token_bucket\", \"sliding_window\", \"fixed_window\" or \"no_limit\"."
                )));
            }
        })
    }
}

/// The `TypeError` of a limiter constructor given an option of the wrong
/// type (PHP adds where the call was made).
fn type_error(
    class: &str,
    position: usize,
    parameter: &str,
    expected: &str,
    given: &Value,
) -> Error {
    Error::Type(format!(
        "{class}::__construct(): Argument #{position} (${parameter}) must be of type {expected}, {} given",
        given.debug_type()
    ))
}

/// An exception a normalizer throws, as the resolver lets it through.
fn thrown(error: &Error) -> OptionsError {
    OptionsError::other(error.class(), error.message())
}

/// An options resolver exception, or the exception a normalizer threw.
fn from_options(error: OptionsError) -> Error {
    let message = String::from_utf8_lossy(error.message().as_bytes()).into_owned();
    match error.class() {
        Class::Other { class, .. } => match class.as_str() {
            "LogicException" => Error::Logic(message),
            "InvalidArgumentException" => Error::InvalidArgument(message),
            "Symfony\\Component\\RateLimiter\\Exception\\InvalidIntervalException" => {
                Error::InvalidInterval(message)
            }
            "DateMalformedIntervalStringException" => Error::DateMalformedInterval(message),
            "Unsupported" => Error::Date(DateError::Unsupported(message)),
            _ => Error::Options(error),
        },
        _ => Error::Options(error),
    }
}

/// The interval normalizer: `$now->diff($now->modify('+'.$interval))`,
/// `$now` being the current second in UTC. A `DateInterval` stays as it is.
fn normalize_interval(interval: &Value) -> Result<Value, OptionsError> {
    if let Value::Object(object) = interval
        && object.downcast_ref::<DateInterval>().is_some()
    {
        return Ok(interval.clone());
    }

    let text = String::from_utf8_lossy(interval.to_php_string().unwrap_or_default().as_bytes())
        .into_owned();
    // Create DateTimeImmutable from unix timestamp, so the default timezone is ignored and we don't need to
    // deal with quirks happening when modifying dates using a timezone with DST.
    let now = php::date_from_seconds(php::float(php::time()));

    let cannot_parse = || {
        OptionsError::other(
            "LogicException",
            format!(
                "Cannot parse interval \"{text}\", please use a valid unit as described on {PARSE_URL}"
            ),
        )
    };
    let now_plus_interval = match now.modify(&format!("+{text}")) {
        Ok(date) => date,
        Err(DateError::MalformedString(_)) => return Err(cannot_parse()),
        Err(error) => return Err(thrown(&Error::Date(error))),
    };

    let diff = now
        .diff(&now_plus_interval)
        .map_err(|e| thrown(&Error::Date(e)))?;
    Ok(Value::new_object(diff.interval))
}

/// The `rate` normalizer: a [`Rate`] of the nested options, or null
/// without an interval.
fn normalize_rate(value: &Value) -> Result<Value, OptionsError> {
    let Value::Array(rate) = value else {
        return Ok(Value::Null);
    };
    let interval = match rate.get(&Key::from("interval")) {
        Some(Value::Object(o)) => match o.downcast_ref::<DateInterval>() {
            Some(interval) => *interval,
            None => return Ok(Value::Null),
        },
        _ => return Ok(Value::Null),
    };
    let amount = match rate.get(&Key::from("amount")) {
        Some(Value::Int(amount)) => *amount,
        _ => 1,
    };

    Rate::new(interval, amount)
        .map(Value::new_object)
        .map_err(|e| thrown(&e))
}

/// The `anchor_at` normalizer.
fn normalize_anchor_at(options: &OptionsResolver, value: &Value) -> Result<Value, OptionsError> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let policy = options.offset_get("policy")?.to_php_string();
    if policy.as_ref().map(PhpString::as_bytes) != Some(b"fixed_window".as_slice()) {
        return Err(OptionsError::other(
            "LogicException",
            "The \"anchor_at\" option is only supported with the \"fixed_window\" policy.",
        ));
    }
    if let Some(date) = date_of(value) {
        return Ok(Value::new_object(DateTimeImmutable::create_from_interface(
            &date,
        )));
    }
    let text =
        String::from_utf8_lossy(value.to_php_string().unwrap_or_default().as_bytes()).into_owned();
    // parse as UTC so timezone-less strings produce a stable timestamp across servers
    match DateTimeImmutable::new(&text, Some(&DateTimeZone::utc())) {
        Ok(date) => Ok(Value::new_object(date)),
        Err(DateError::Unsupported(message)) => {
            Err(thrown(&Error::Date(DateError::Unsupported(message))))
        }
        Err(_) => Err(OptionsError::other(
            "InvalidArgumentException",
            format!("Cannot parse \"anchor_at\" value \"{text}\"."),
        )),
    }
}

/// `$rate instanceof Rate` for an option value.
impl RateLimiterFactory {
    /// The `anchor_at` option, normalized.
    pub fn anchor_at(&self) -> Option<DateTimeImmutable> {
        date_of(&self.option("anchor_at"))
    }

    /// The `rate` option, normalized.
    pub fn rate(&self) -> Option<Rate> {
        match self.option("rate") {
            Value::Object(o) => {
                let object: &dyn PhpObject = &*o;
                object.downcast_ref::<Rate>().cloned()
            }
            _ => None,
        }
    }
}
