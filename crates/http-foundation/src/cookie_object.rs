//! A `Cookie` as a PHP object, for code that keeps one in a PHP value
//! (a request attribute, ...), with its methods by name.
//!
//! Upstream: none

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::bag_object::Arguments;
use crate::cookie::{Cookie, Expire, Options};
use crate::exception::Result;
use crate::request_object::thrown;

/// `Cookie::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\Cookie";

/// Upstream's public methods.
const METHODS: [&str; 21] = [
    "withValue",
    "withDomain",
    "withExpires",
    "withPath",
    "withSecure",
    "withHttpOnly",
    "withRaw",
    "withSameSite",
    "withPartitioned",
    "getValue",
    "getName",
    "getDomain",
    "getExpiresTime",
    "getMaxAge",
    "getPath",
    "isSecure",
    "isHttpOnly",
    "isCleared",
    "isRaw",
    "isPartitioned",
    "getSameSite",
];

/// `Symfony\Component\HttpFoundation\Cookie` as a PHP object.
#[derive(Debug, Clone)]
pub struct CookieObject(Cookie);

impl CookieObject {
    /// The object of `cookie`, as a value.
    #[must_use]
    pub fn value(cookie: Cookie) -> Value {
        Value::Object(Arc::new(Self(cookie)))
    }

    /// `new Cookie(...$arguments)`, and `Cookie::create(...$arguments)`.
    ///
    /// # Errors
    ///
    /// As [`Cookie::new`].
    pub fn construct(arguments: &[Value]) -> std::result::Result<Value, Thrown> {
        let given = Arguments(arguments);
        let defaults = Options::default();
        let options = Options {
            value: given.nullable(1),
            expire: expire(&given.value(2)),
            path: match arguments.get(3) {
                None => defaults.path,
                Some(_) => given.nullable(3),
            },
            domain: given.nullable(4),
            secure: given.given(5).then(|| given.flag(5, false)),
            http_only: given.flag(6, true),
            raw: given.flag(7, false),
            same_site: match arguments.get(8) {
                None => defaults.same_site,
                Some(_) => given.nullable(8),
            },
            partitioned: given.flag(9, false),
        };
        Cookie::new(given.string(0), options)
            .map(Self::value)
            .map_err(|error| thrown(&error))
    }

    /// The methods `with...()`.
    fn with(&self, name: &str, arguments: &Arguments<'_>) -> Option<Result<Cookie>> {
        let cookie = &self.0;
        Some(match name {
            "withvalue" => Ok(cookie.with_value(arguments.nullable(0))),
            "withdomain" => cookie.with_domain(arguments.nullable(0)),
            "withexpires" => cookie.with_expires(expire(&arguments.value(0))),
            "withpath" => cookie.with_path(arguments.string(0)),
            "withsecure" => cookie.with_secure(arguments.flag(0, true)),
            "withhttponly" => Ok(cookie.with_http_only(arguments.flag(0, true))),
            "withraw" => cookie.with_raw(arguments.flag(0, true)),
            "withsamesite" => {
                let same_site = arguments.given(0).then(|| arguments.text(0));
                cookie.with_same_site(same_site.as_deref())
            }
            "withpartitioned" => Ok(cookie.with_partitioned(arguments.flag(0, true))),
            _ => return None,
        })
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

/// `int|string|\DateTimeInterface $expire`.
fn expire(value: &Value) -> Expire {
    match value {
        Value::String(text) => Expire::Text(text.clone()),
        Value::Object(_) => date_of(value).map_or_else(Expire::default, |date| {
            Expire::Timestamp(date.get_timestamp())
        }),
        value => Expire::Timestamp(to_int(value)),
    }
}

fn nullable(text: Option<&PhpString>) -> Value {
    text.cloned().map_or(Value::Null, Value::String)
}

impl PhpObject for CookieObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|&method| method.to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let cookie = &self.0;
        let name = name.to_ascii_lowercase();
        Some(Ok(match name.as_str() {
            "getvalue" => nullable(cookie.value()),
            "getname" => Value::String(cookie.name().clone()),
            "getdomain" => nullable(cookie.domain()),
            "getexpirestime" => Value::Int(cookie.expires_time()),
            "getmaxage" => Value::Int(cookie.max_age()),
            "getpath" => Value::String(cookie.path().clone()),
            "issecure" => Value::Bool(cookie.is_secure()),
            "ishttponly" => Value::Bool(cookie.is_http_only()),
            "iscleared" => Value::Bool(cookie.is_cleared()),
            "israw" => Value::Bool(cookie.is_raw()),
            "ispartitioned" => Value::Bool(cookie.is_partitioned()),
            "getsamesite" => cookie
                .same_site()
                .map_or(Value::Null, |found| Value::string(found.as_str())),
            "__tostring" => Value::String(cookie.to_php_string()),
            name => {
                let other = self.with(name, &Arguments(arguments))?;
                return Some(other.map(Self::value).map_err(|error| thrown(&error)));
            }
        }))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.0.to_php_string())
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
