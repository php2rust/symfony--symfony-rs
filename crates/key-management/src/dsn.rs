//! Port of Symfony\Component\KeyManagement\Dsn.php: a KMS connection
//! string, `scheme://[user[:password]@]host[:port][/path][?option=value]`.
//!
//! The object is a secret: it has the password and any inline key. PHP
//! hides it from stack traces with `#[\SensitiveParameter]`; here its
//! `Debug` output has only the scheme and the names of the options.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Dsn.php

use std::fmt;

use php2rs_compatibility_tools::value::url::{parse_url, rawurldecode};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, vars};

use crate::exception::{Result, invalid_argument, text};

/// `final class Dsn`.
#[derive(Clone, PartialEq, Default)]
pub struct Dsn {
    pub scheme: String,
    pub host: Option<PhpString>,
    pub user: Option<PhpString>,
    pub password: Option<PhpString>,
    pub port: Option<i64>,
    pub path: PhpString,
    pub options: PhpArray,
}

impl fmt::Debug for Dsn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dsn")
            .field("scheme", &self.scheme)
            .field("options", &self.options.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

const NO_HOST: &[u8] = b"__no_host__";

/// `preg_replace('#^([\w+.-]+://)(?=[/?]|$)#', '$1__no_host__', $dsn, 1)`:
/// `parse_url()` refuses an authority that is empty.
fn with_host(dsn: &[u8]) -> Vec<u8> {
    let scheme = dsn
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric() || b"_+.-".contains(byte))
        .count();
    let end = scheme + 3;
    // `$` also matches before a last line break.
    let is_empty = matches!(dsn.get(end..), Some([] | [b'/' | b'?', ..] | [b'\n']));
    if scheme == 0 || !dsn[scheme..].starts_with(b"://") || !is_empty {
        return dsn.to_vec();
    }
    [&dsn[..end], NO_HOST, &dsn[end..]].concat()
}

impl Dsn {
    /// `Dsn::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Dsn";

    /// `new Dsn($scheme)`: the other fields are public.
    pub fn new(scheme: impl Into<String>) -> Self {
        Self {
            scheme: scheme.into(),
            ..Self::default()
        }
    }

    /// `Dsn::fromString($dsn)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a string that is no URL, or that has
    /// no scheme.
    pub fn from_string(dsn: &[u8]) -> Result<Self> {
        let Some(parts) = parse_url(&with_host(dsn)) else {
            return Err(invalid_argument("The KMS DSN is invalid."));
        };
        let Some(scheme) = parts.scheme else {
            return Err(invalid_argument("The KMS DSN must contain a scheme."));
        };
        let decoded = |part: Option<Vec<u8>>| {
            part.filter(|part| !part.is_empty())
                .map(|part| PhpString::from(rawurldecode(&part)))
        };

        Ok(Self {
            // A scheme of `parse_url()` is ASCII letters, digits and `+.-`.
            scheme: String::from_utf8_lossy(&scheme).into_owned(),
            host: parts
                .host
                .filter(|host| host != NO_HOST)
                .map(PhpString::from),
            user: decoded(parts.user),
            password: decoded(parts.pass),
            port: parts.port,
            path: PhpString::from(parts.path.unwrap_or_default()),
            options: vars::parse_str(&parts.query.unwrap_or_default()),
        })
    }

    /// `getOption($key)`: `None` where PHP gives the default, which is for
    /// an option that is missing or null.
    pub fn get_option(&self, key: &str) -> Option<&Value> {
        self.options
            .get(&Key::from(key))
            .filter(|value| !value.is_null())
    }

    /// `getRequiredOption($key)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the option is missing.
    pub fn get_required_option(&self, key: &str) -> Result<&Value> {
        self.options.get(&Key::from(key)).ok_or_else(|| {
            invalid_argument(text(&[
                b"Required DSN option \"",
                key.as_bytes(),
                b"\" is missing.",
            ]))
        })
    }
}
