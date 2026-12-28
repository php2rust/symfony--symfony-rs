//! A `Cookie` as a PHP object, for code that keeps one in a PHP value
//! (a request attribute, ...).
//!
//! Upstream: none

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Value};

use crate::cookie::Cookie;

/// `Cookie::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\Cookie";

/// `Symfony\Component\HttpFoundation\Cookie` as a PHP object.
#[derive(Debug, Clone)]
pub struct CookieObject(Cookie);

impl CookieObject {
    /// The object of `cookie`, as a value.
    #[must_use]
    pub fn value(cookie: Cookie) -> Value {
        Value::Object(Arc::new(Self(cookie)))
    }

    /// The cookie of a value that holds a `CookieObject`.
    #[must_use]
    pub fn cookie(value: &Value) -> Option<Cookie> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn Any + Send + Sync> = Object::clone(object);
        any.downcast::<Self>().ok().map(|object| object.0.clone())
    }
}

impl PhpObject for CookieObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let cookie = &self.0;
        let mut p = PhpArray::new();
        p.insert("name", Value::String(cookie.name().clone()));
        p.insert(
            "value",
            cookie
                .value()
                .map_or(Value::Null, |v| Value::String(v.clone())),
        );
        p.insert(
            "domain",
            cookie
                .domain()
                .map_or(Value::Null, |v| Value::String(v.clone())),
        );
        p.insert("expire", Value::Int(cookie.expires_time()));
        p.insert("path", Value::String(cookie.path().clone()));
        p.insert("secure", Value::Bool(cookie.is_secure()));
        p.insert("httpOnly", Value::Bool(cookie.is_http_only()));
        p.insert("raw", Value::Bool(cookie.is_raw()));
        p.insert(
            "sameSite",
            cookie
                .same_site()
                .map_or(Value::Null, |v| Value::string(v.as_str())),
        );
        p.insert("partitioned", Value::Bool(cookie.is_partitioned()));
        p
    }
}
