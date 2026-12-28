//! Port of Symfony\Component\Translation\Provider\Dsn.php: a translation
//! provider DSN (`scheme://user:password@host:port/path?options`), read
//! with PHP's `parse_url()` and `parse_str()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Provider/Dsn.php

use php2rs_compatibility_tools::value::url::{parse_url, rawurldecode};
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::exception::{Class, Error, missing_required_option};

/// `Dsn`.
#[derive(Clone, PartialEq)]
pub struct Dsn {
    scheme: PhpString,
    host: PhpString,
    user: Option<PhpString>,
    password: Option<PhpString>,
    port: Option<i64>,
    path: Option<PhpString>,
    options: PhpArray,
    #[expect(
        clippy::struct_field_names,
        reason = "upstream's property, read by getOriginalDsn()"
    )]
    original_dsn: PhpString,
}

impl std::fmt::Debug for Dsn {
    /// The DSN is a `#[\SensitiveParameter]`: no password shown.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dsn")
            .field("scheme", &self.scheme)
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

/// `'' !== ($params[$name] ?? '') ? rawurldecode($params[$name]) : null`.
fn decoded(part: Option<&Vec<u8>>) -> Option<PhpString> {
    part.filter(|part| !part.is_empty())
        .map(|part| PhpString::from(rawurldecode(part)))
}

impl Dsn {
    /// `new Dsn($dsn)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a DSN `parse_url()` refuses, or one
    /// without a scheme or a host.
    pub fn new(dsn: impl Into<PhpString>) -> Result<Self, Error> {
        let original_dsn = dsn.into();
        let Some(params) = parse_url(original_dsn.as_bytes()) else {
            return Err(Error::new(
                Class::InvalidArgument,
                "The translation provider DSN is invalid.",
            ));
        };
        let Some(scheme) = params.scheme.clone() else {
            return Err(Error::new(
                Class::InvalidArgument,
                "The translation provider DSN must contain a scheme.",
            ));
        };
        let Some(host) = params.host.clone() else {
            return Err(Error::new(
                Class::InvalidArgument,
                "The translation provider DSN must contain a host (use \"default\" by default).",
            ));
        };
        Ok(Self {
            scheme: scheme.into(),
            host: host.into(),
            user: decoded(params.user.as_ref()),
            password: decoded(params.pass.as_ref()),
            port: params.port,
            path: params.path.clone().map(PhpString::from),
            options: parse_str(params.query.as_deref().unwrap_or_default()),
            original_dsn,
        })
    }

    /// `getScheme()`.
    pub const fn get_scheme(&self) -> &PhpString {
        &self.scheme
    }

    /// `getHost()`.
    pub const fn get_host(&self) -> &PhpString {
        &self.host
    }

    /// `getUser()`.
    pub const fn get_user(&self) -> Option<&PhpString> {
        self.user.as_ref()
    }

    /// `getPassword()`.
    pub const fn get_password(&self) -> Option<&PhpString> {
        self.password.as_ref()
    }

    /// `getPort($default)`.
    pub fn get_port(&self, default: Option<i64>) -> Option<i64> {
        self.port.or(default)
    }

    /// `getOption($key, $default)`: `$default` when the option is missing
    /// or `null`.
    pub fn get_option(&self, key: &str, default: Value) -> Value {
        match self.options.get(&Key::from_bytes(key.as_bytes())) {
            Some(Value::Null) | None => default,
            Some(value) => value.clone(),
        }
    }

    /// `getRequiredOption($key)`.
    ///
    /// # Errors
    ///
    /// `MissingRequiredOptionException` for an option that is missing or
    /// blank after `trim()`; PHP's `\TypeError` from `trim()` for an array
    /// option (`?a[]=1`).
    pub fn get_required_option(&self, key: &str) -> Result<Value, Error> {
        let Some(value) = self.options.get(&Key::from_bytes(key.as_bytes())) else {
            return Err(missing_required_option(key, None));
        };
        let text = match value {
            Value::Array(_) => {
                return Err(Error::new(
                    Class::TypeError,
                    "trim(): Argument #1 ($string) must be of type string, array given",
                ));
            }
            other => other.to_php_string().unwrap_or_default(),
        };
        if php2rs_compatibility_tools::value::string::trim(text.as_bytes()).is_empty() {
            return Err(missing_required_option(key, None));
        }
        Ok(value.clone())
    }

    /// `getOptions()`.
    pub const fn get_options(&self) -> &PhpArray {
        &self.options
    }

    /// `getPath()`.
    pub const fn get_path(&self) -> Option<&PhpString> {
        self.path.as_ref()
    }

    /// `getOriginalDsn()`.
    pub const fn get_original_dsn(&self) -> &PhpString {
        &self.original_dsn
    }
}
