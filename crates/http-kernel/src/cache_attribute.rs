//! Port of Symfony\Component\HttpKernel\Attribute\Cache.php: the
//! `#[Cache]` attribute, which describes the default HTTP cache headers
//! of a controller's response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/Cache.php
//!
//! An attribute is an object that the controller events give to their
//! listeners, and `CacheAttributeListener` changes it (`$cache->if`,
//! `$cache->lastModified`, `$cache->etag` and `$cache->variables` take
//! their evaluated values). So the attribute value is a [`CacheObject`]:
//! one shared [`Cache`] behind a lock. A string in `lastModified`,
//! `etag` or `if` is an expression, as in PHP; a [`Dynamic::Closure`] is
//! a `\Closure`. `variables` is not readonly here.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_expression_language::expression::Expression;
use symfony_http_foundation::request_stack::RequestHandle;

/// `Symfony\Component\HttpKernel\Attribute\Cache`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Attribute\\Cache";

/// A closure the listener calls with the controller's named arguments,
/// the request and the controller object (`null` for a closure
/// controller).
pub type CacheClosure =
    Arc<dyn Fn(&PhpArray, &RequestHandle, &Value) -> Result<Value, Thrown> + Send + Sync>;

/// `int|string`: a number of seconds, or a `strtotime()` relative time
/// such as `"1 day"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Time {
    Seconds(i64),
    Text(String),
}

impl From<i64> for Time {
    fn from(seconds: i64) -> Self {
        Self::Seconds(seconds)
    }
}

impl From<&str> for Time {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl Time {
    fn value(&self) -> Value {
        match self {
            Self::Seconds(seconds) => Value::Int(*seconds),
            Self::Text(text) => Value::from(text.as_str()),
        }
    }
}

/// A value that is given, or computed when the controller runs: a value
/// (a string is an expression), an `Expression` or a `\Closure`.
#[derive(Clone)]
pub enum Dynamic {
    Value(Value),
    Expression(Expression),
    Closure(CacheClosure),
}

impl fmt::Debug for Dynamic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(value) => f.debug_tuple("Value").field(value).finish(),
            Self::Expression(expression) => f.debug_tuple("Expression").field(expression).finish(),
            Self::Closure(_) => f.write_str("Closure"),
        }
    }
}

impl Dynamic {
    /// A closure.
    pub fn closure(
        f: impl Fn(&PhpArray, &RequestHandle, &Value) -> Result<Value, Thrown> + Send + Sync + 'static,
    ) -> Self {
        Self::Closure(Arc::new(f))
    }

    fn value(&self) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            Self::Expression(expression) => Value::new_object(expression.clone()),
            Self::Closure(_) => Value::Null,
        }
    }
}

impl From<Value> for Dynamic {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

impl From<bool> for Dynamic {
    fn from(value: bool) -> Self {
        Self::Value(Value::Bool(value))
    }
}

impl From<&str> for Dynamic {
    fn from(source: &str) -> Self {
        Self::Value(Value::from(source))
    }
}

impl From<Expression> for Dynamic {
    fn from(expression: Expression) -> Self {
        Self::Expression(expression)
    }
}

/// `new Cache(...)`: the named arguments are the fields (build one with
/// `Cache { smaxage: Some(1.into()), ..Cache::default() }`).
#[derive(Debug, Clone)]
pub struct Cache {
    /// `$expires`: a `strtotime()` date.
    pub expires: Option<String>,
    /// `$maxage`.
    pub maxage: Option<Time>,
    /// `$smaxage`.
    pub smaxage: Option<Time>,
    /// `$public`.
    pub public: Option<bool>,
    /// `$mustRevalidate`.
    pub must_revalidate: bool,
    /// `$vary`.
    pub vary: Vec<String>,
    /// `$lastModified`: a `\DateTimeInterface` value, or what computes one.
    pub last_modified: Option<Dynamic>,
    /// `$etag`.
    pub etag: Option<Dynamic>,
    /// `$maxStale`.
    pub max_stale: Option<Time>,
    /// `$staleWhileRevalidate`.
    pub stale_while_revalidate: Option<Time>,
    /// `$staleIfError`.
    pub stale_if_error: Option<Time>,
    /// `$noStore`.
    pub no_store: Option<bool>,
    /// `$if`: a bool, or what computes one.
    pub r#if: Dynamic,
    /// `$target`: the caches the directives are for, as RFC 9213 defines
    /// them; set by [`Self::with_target`]. Only `maxage`, `public`,
    /// `must_revalidate`, `stale_while_revalidate`, `stale_if_error` and
    /// `no_store` apply to a targeted cache.
    pub target: Vec<String>,
    /// `$variables`: what the expressions and closures were given; unset
    /// (`None`) until the listener sets it.
    pub variables: Option<PhpArray>,
}

impl Default for Cache {
    fn default() -> Self {
        Self {
            expires: None,
            maxage: None,
            smaxage: None,
            public: None,
            must_revalidate: false,
            vary: Vec::new(),
            last_modified: None,
            etag: None,
            max_stale: None,
            stale_while_revalidate: None,
            stale_if_error: None,
            no_store: None,
            r#if: Dynamic::Value(Value::Bool(true)),
            target: Vec::new(),
            variables: None,
        }
    }
}

impl Cache {
    /// The constructor's `$target` argument: `"CDN"` sets the
    /// `CDN-Cache-Control` header instead of `Cache-Control`. Each name is
    /// kept once, without regard to case.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for an empty name, or when an
    /// argument is set that does not apply to a targeted cache.
    pub fn with_target(mut self, target: &[&str]) -> Result<Self, Thrown> {
        let error = |message| Thrown::new("InvalidArgumentException", message, 0);
        self.target = Vec::new();
        for name in target {
            if name.is_empty() {
                return Err(error(format!(
                    "The \"$target\" argument of \"{CLASS}\" must be a non-empty string or a list of non-empty strings."
                )));
            }
            if !self.target.iter().any(|t| t.eq_ignore_ascii_case(name)) {
                self.target.push((*name).to_owned());
            }
        }
        if self.target.is_empty() {
            return Ok(self);
        }

        for (name, is_set) in [
            ("expires", self.expires.is_some()),
            ("smaxage", self.smaxage.is_some()),
            ("vary", !self.vary.is_empty()),
            ("lastModified", self.last_modified.is_some()),
            ("etag", self.etag.is_some()),
            ("maxStale", self.max_stale.is_some()),
        ] {
            if is_set {
                return Err(error(format!(
                    "The \"${name}\" argument of \"{CLASS}\" cannot be used with \"$target\". Only \"$maxage\", \"$public\", \"$mustRevalidate\", \"$staleWhileRevalidate\", \"$staleIfError\" and \"$noStore\" apply to a targeted cache."
                )));
            }
        }
        Ok(self)
    }

    /// The attribute object.
    pub fn value(self) -> Value {
        Value::new_object(CacheObject::new(self))
    }
}

/// The attribute as a PHP object: one [`Cache`] that every holder of the
/// value shares.
#[derive(Debug)]
pub struct CacheObject {
    cache: Mutex<Cache>,
    /// `$evaluatedAttributes[$cache]` of `CacheAttributeListener`: whether
    /// the attribute, dispatched before the controller, was evaluated.
    evaluated: Mutex<Option<bool>>,
}

impl CacheObject {
    const fn new(cache: Cache) -> Self {
        Self {
            cache: Mutex::new(cache),
            evaluated: Mutex::new(None),
        }
    }

    pub(crate) fn evaluated(&self) -> Option<bool> {
        *self
            .evaluated
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set_evaluated(&self, evaluated: bool) {
        *self
            .evaluated
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(evaluated);
    }

    /// The attribute in `value`, if it holds one.
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }

    /// A copy of the attribute's fields.
    pub fn get(&self) -> Cache {
        self.with(|cache| cache.clone())
    }

    /// Reads or changes the attribute.
    pub fn with<R>(&self, f: impl FnOnce(&mut Cache) -> R) -> R {
        f(&mut self.cache.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl PhpObject for CacheObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let cache = self.get();
        let time = |t: &Option<Time>| t.as_ref().map_or(Value::Null, Time::value);
        let flag = |b: Option<bool>| b.map_or(Value::Null, Value::Bool);
        let dynamic = |d: &Option<Dynamic>| d.as_ref().map_or(Value::Null, Dynamic::value);
        let mut properties = PhpArray::new();
        if let Some(variables) = &cache.variables {
            properties.insert("variables", Value::Array(variables.clone()));
        }
        properties.insert(
            "expires",
            cache.expires.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert("maxage", time(&cache.maxage));
        properties.insert("smaxage", time(&cache.smaxage));
        properties.insert("public", flag(cache.public));
        properties.insert("mustRevalidate", Value::Bool(cache.must_revalidate));
        properties.insert(
            "vary",
            Value::Array(PhpArray::list(
                cache.vary.iter().map(|v| Value::from(v.as_str())),
            )),
        );
        properties.insert("lastModified", dynamic(&cache.last_modified));
        properties.insert("etag", dynamic(&cache.etag));
        properties.insert("maxStale", time(&cache.max_stale));
        properties.insert("staleWhileRevalidate", time(&cache.stale_while_revalidate));
        properties.insert("staleIfError", time(&cache.stale_if_error));
        properties.insert("noStore", flag(cache.no_store));
        properties.insert("if", cache.r#if.value());
        properties.insert(
            "target",
            Value::Array(PhpArray::list(
                cache.target.iter().map(|t| Value::from(t.as_str())),
            )),
        );
        properties
    }
}
