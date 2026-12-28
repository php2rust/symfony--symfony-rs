//! Port of Symfony\Component\HttpClient\CachePolicy.php: decides how a
//! response is stored by `CachingHttpClient`.
//!
//! The `extra.cache_policy` option is a PHP callable that receives the
//! policy as an object. [`CachePolicy::hook`] makes one from a Rust
//! function; a callable written another way reads the policy with
//! `downcast_ref::<CachePolicy>()` or calls its PHP methods.
//!
//! Upstream: symfony/http-client CachePolicy.php

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_cache_contracts::RESERVED_CHARACTERS;

use crate::callback::{self, Callback};
use crate::exception::{Exception, Result};

/// `CachePolicy`.
#[derive(Default)]
pub struct CachePolicy(Mutex<Fields>);

#[derive(Default)]
struct Fields {
    tags: Vec<Vec<u8>>,
    ttl: Option<i64>,
    body_tag_resolver: Option<Value>,
}

impl CachePolicy {
    /// `CachePolicy::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpClient\\CachePolicy";

    /// `new CachePolicy()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `function (CachePolicy $cache, int $statusCode, array $headers) {
    /// ... }`: a value for the `extra.cache_policy` option.
    pub fn hook(f: impl Fn(&Self, i64, &PhpArray) -> Result<()> + Send + Sync + 'static) -> Value {
        Callback::object(move |arguments| {
            let (Some(Value::Object(policy)), Some(Value::Int(status_code)), Some(headers)) = (
                arguments.first(),
                arguments.get(1),
                arguments.get(2).and_then(Value::as_array),
            ) else {
                return Err(Self::argument_error());
            };
            let policy = policy
                .downcast_ref::<Self>()
                .ok_or_else(Self::argument_error)?;
            f(policy, *status_code, headers)?;

            Ok(Value::Null)
        })
    }

    fn argument_error() -> Exception {
        Exception::other(
            "TypeError",
            format!(
                "The cache policy callable must be given a {} with the status code and the headers.",
                Self::CLASS
            ),
        )
    }

    fn lock(&self) -> MutexGuard<'_, Fields> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `tag($tags)`: tags the stored response, so that it can be
    /// invalidated with `TagAwareCacheInterface::invalidateTags()`. `tags`
    /// is a string or an array of strings.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an empty tag, a tag that is no
    /// string, or one with a reserved character.
    pub fn tag(&self, tags: impl Into<Value>) -> Result<&Self> {
        let tags = match tags.into() {
            tag @ Value::String(_) => vec![tag],
            Value::Array(tags) => tags.values().cloned().collect(),
            other => {
                return Err(Exception::other(
                    "TypeError",
                    format!(
                        "{}::tag(): Argument #1 ($tags) must be of type Traversable|array|string, {} given",
                        Self::CLASS,
                        other.debug_type()
                    ),
                ));
            }
        };

        for tag in tags {
            let text = match &tag {
                Value::String(text) if !text.as_bytes().is_empty() => text.as_bytes(),
                _ => {
                    return Err(Exception::invalid_argument(format!(
                        "Cache tags must be non-empty strings, \"{}\" given.",
                        tag.debug_type()
                    )));
                }
            };

            if text
                .iter()
                .any(|b| RESERVED_CHARACTERS.as_bytes().contains(b))
            {
                return Err(Exception::invalid_argument(
                    [
                        b"The cache tag \"".as_slice(),
                        text,
                        b"\" contains one of the reserved characters \"",
                        RESERVED_CHARACTERS.as_bytes(),
                        b"\".",
                    ]
                    .concat(),
                ));
            }

            self.lock().tags.push(text.to_vec());
        }

        Ok(self)
    }

    /// `expiresAfter($ttl)`: stores the response for the given number of
    /// seconds, whatever its cache directives say. This makes a response
    /// cacheable that would not be, and replaces the freshness lifetime
    /// computed from its headers; `None` falls back to those headers.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a negative number.
    pub fn expires_after(&self, ttl: Option<i64>) -> Result<&Self> {
        if let Some(ttl) = ttl.filter(|&ttl| ttl < 0) {
            return Err(Exception::invalid_argument(format!(
                "The cache TTL must be a positive number of seconds, \"{ttl}\" given."
            )));
        }

        self.lock().ttl = ttl;

        Ok(self)
    }

    /// `tagFromBody($resolver)`: tags the stored response with tags
    /// computed from its body, by a callable that gets it as a string and
    /// gives an array of strings. It is called once the body has been
    /// received, which requires the `buffer` option to be true; the tags
    /// are dropped and a warning is logged otherwise.
    pub fn tag_from_body(&self, resolver: Value) -> &Self {
        self.lock().body_tag_resolver = Some(resolver);

        self
    }

    /// `getTags()`.
    pub(crate) fn get_tags(&self) -> Vec<Vec<u8>> {
        merge_cache_tags(&[], &self.lock().tags)
    }

    /// `getTtl()`.
    pub(crate) fn get_ttl(&self) -> Option<i64> {
        self.lock().ttl
    }

    /// `getBodyTagResolver()`.
    pub(crate) fn get_body_tag_resolver(&self) -> Option<Value> {
        self.lock().body_tag_resolver.clone()
    }
}

/// `CachingHttpClient::mergeCacheTags(...$tagSets)`: the tags of both sets
/// in order, without duplicates.
pub(crate) fn merge_cache_tags(a: &[Vec<u8>], b: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut merged: Vec<Vec<u8>> = Vec::new();
    for tag in a.iter().chain(b) {
        if !merged.contains(tag) {
            merged.push(tag.clone());
        }
    }
    merged
}

/// `CachingHttpClient::resolveCacheTagsFromBody($resolver, $body)`.
pub(crate) fn resolve_cache_tags_from_body(resolver: &Value, body: &[u8]) -> Result<Vec<Vec<u8>>> {
    let policy = CachePolicy::new();
    policy.tag(callback::call(resolver, &[Value::String(body.into())])?)?;

    Ok(policy.get_tags())
}

impl fmt::Debug for CachePolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::CLASS)
    }
}

impl PhpObject for CachePolicy {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["tag", "expiresAfter", "tagFromBody"]
            .map(str::to_owned)
            .to_vec()
    }

    /// The methods give `null` where PHP gives the policy itself.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or_default();
        let result = match name.to_ascii_lowercase().as_str() {
            "tag" => self.tag(argument).map(|_| ()),
            "expiresafter" => {
                let ttl = (!argument.is_null())
                    .then(|| php2rs_compatibility_tools::value::numeric::int_cast(&argument));
                self.expires_after(ttl).map(|_| ())
            }
            "tagfrombody" => {
                self.tag_from_body(argument);
                Ok(())
            }
            _ => return None,
        };
        Some(result.map(|()| Value::Null).map_err(|e| e.to_thrown()))
    }
}
