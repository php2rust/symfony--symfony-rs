//! Port of Symfony\Component\HttpFoundation\TargetedCacheControl.php: the
//! cache directives addressed to one cache, as RFC 9213 defines them.
//!
//! A cache that knows itself as "CDN" reads "CDN-Cache-Control" and ignores
//! "Cache-Control"; every other cache does the opposite. Thus a CDN can keep
//! a response for hours while browsers do not store it. There is no
//! `s-maxage` counterpart to `setMaxAge()`: the target already names the
//! cache.
//!
//! PHP shares the header bag with the response; here the object borrows it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation TargetedCacheControl.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::exception::{Class, Error, Result};
use crate::header_bag::ResponseHeaderBag;
use crate::header_utils;

/// `TargetedCacheControl`, made by
/// [`Response::cache_control`](crate::response::Response::cache_control).
#[derive(Debug)]
pub struct TargetedCacheControl<'a> {
    headers: &'a mut ResponseHeaderBag,
    header: String,
}

/// RFC 9213 section 2: the target is a token.
fn is_token(target: &str) -> bool {
    !target.is_empty()
        && target
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+.^_`|~-".contains(&b))
}

/// `strtolower($directive)` as an array key.
fn key(directive: &str) -> Key {
    Key::from_bytes(directive.to_ascii_lowercase().as_bytes())
}

impl<'a> TargetedCacheControl<'a> {
    /// `new TargetedCacheControl($headers, $target)`.
    pub fn new(headers: &'a mut ResponseHeaderBag, target: &str) -> Result<Self> {
        if !is_token(target) {
            return Err(Error::new(
                Class::PhpInvalidArgument,
                format!("The cache-control target \"{target}\" is not a valid token."),
            ));
        }
        Ok(Self {
            headers,
            header: format!("{target}-Cache-Control"),
        })
    }

    /// `setMaxAge($value)`.
    pub fn set_max_age(&mut self, value: i64) -> Result<&mut Self> {
        self.set("max-age", value.to_string().as_str())
    }

    /// `setStaleWhileRevalidate($value)`.
    pub fn set_stale_while_revalidate(&mut self, value: i64) -> Result<&mut Self> {
        self.set("stale-while-revalidate", value.to_string().as_str())
    }

    /// `setStaleIfError($value)`.
    pub fn set_stale_if_error(&mut self, value: i64) -> Result<&mut Self> {
        self.set("stale-if-error", value.to_string().as_str())
    }

    /// `setPublic()`.
    pub fn set_public(&mut self) -> Result<&mut Self> {
        self.set("public", true)?.remove("private")
    }

    /// `setPrivate()`.
    pub fn set_private(&mut self) -> Result<&mut Self> {
        self.set("private", true)?.remove("public")
    }

    /// `setImmutable($immutable)`.
    pub fn set_immutable(&mut self, immutable: bool) -> Result<&mut Self> {
        self.set("immutable", immutable)
    }

    /// `setNoStore($noStore)`.
    pub fn set_no_store(&mut self, no_store: bool) -> Result<&mut Self> {
        self.set("no-store", no_store)
    }

    /// `set($directive, $value)`: adds or replaces a directive; `value` is a
    /// string, `true`, or `false`, which removes the directive.
    pub fn set(&mut self, directive: &str, value: impl Into<Value>) -> Result<&mut Self> {
        let value = value.into();
        if matches!(value, Value::Bool(false)) {
            return self.remove(directive);
        }
        let mut directives = self.all()?;
        directives.insert(key(directive), value);
        self.write(directives)
    }

    /// `remove($directive)`.
    pub fn remove(&mut self, directive: &str) -> Result<&mut Self> {
        let mut directives = self.all()?;
        directives.remove(&key(directive));
        self.write(directives)
    }

    /// `has($directive)`.
    pub fn has(&self, directive: &str) -> Result<bool> {
        Ok(self.all()?.contains_key(&key(directive)))
    }

    /// `get($directive)`: a string, `true` for a directive without a value,
    /// or null.
    pub fn get(&self, directive: &str) -> Result<Value> {
        Ok(self
            .all()?
            .get(&key(directive))
            .cloned()
            .unwrap_or_default())
    }

    /// `all()`: the directives by their names.
    pub fn all(&self) -> Result<PhpArray> {
        let header: Vec<Vec<u8>> = self
            .headers
            .all_of(&self.header)
            .into_iter()
            .map(|value| value.unwrap_or_default().as_bytes().to_vec())
            .collect();
        if header.is_empty() {
            return Ok(PhpArray::new());
        }
        header_utils::combine(&header_utils::split(&header.join(&b", "[..]), b",=")?)
    }

    fn write(&mut self, mut directives: PhpArray) -> Result<&mut Self> {
        if directives.is_empty() {
            self.headers.remove(&self.header);
            return Ok(self);
        }
        directives.ksort();
        let value: PhpString = header_utils::to_string(&directives, b",")?;
        self.headers.set(self.header.as_bytes(), value, true)?;
        Ok(self)
    }
}
