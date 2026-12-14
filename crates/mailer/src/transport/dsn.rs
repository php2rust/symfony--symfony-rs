//! Port of Symfony\Component\Mailer\Transport\Dsn.php: a transport DSN
//! (`scheme://user:pass@host:port?options`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Dsn.php

use php_value::{Key, PhpArray, Value};

use crate::exception::{Error, Result};

/// `final class Dsn`.
#[derive(Debug, Clone, PartialEq)]
pub struct Dsn {
    scheme: String,
    host: String,
    user: Option<String>,
    password: Option<String>,
    port: Option<i64>,
    options: PhpArray,
}

impl Dsn {
    /// `new Dsn($scheme, $host, $user, $password, $port, $options)`.
    pub fn new(
        scheme: impl Into<String>,
        host: impl Into<String>,
        user: Option<String>,
        password: Option<String>,
        port: Option<i64>,
        options: PhpArray,
    ) -> Self {
        Self {
            scheme: scheme.into(),
            host: host.into(),
            user,
            password,
            port,
            options,
        }
    }

    /// `Dsn::fromString($dsn)`.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` for a DSN `parse_url()` refuses, or
    /// without a scheme or a host.
    pub fn from_string(dsn: &str) -> Result<Self> {
        let Some(params) = php_value::url::parse_url(dsn.as_bytes()) else {
            return Err(Error::invalid_argument("The mailer DSN is invalid."));
        };
        let text = |part: &Option<Vec<u8>>| {
            part.as_ref()
                .map(|b| String::from_utf8_lossy(b).into_owned())
        };
        let Some(scheme) = text(&params.scheme) else {
            return Err(Error::invalid_argument(
                "The mailer DSN must contain a scheme.",
            ));
        };
        let Some(host) = text(&params.host) else {
            return Err(Error::invalid_argument(
                "The mailer DSN must contain a host (use \"default\" by default).",
            ));
        };
        let decoded = |part: &Option<Vec<u8>>| {
            part.as_ref()
                .filter(|b| !b.is_empty())
                .map(|b| String::from_utf8_lossy(&php_value::url::rawurldecode(b)).into_owned())
        };
        let user = decoded(&params.user);
        let password = decoded(&params.pass);
        let query = params.query.unwrap_or_default();
        let options = php_value::vars::parse_str(&query);
        Ok(Self::new(
            scheme,
            host,
            user,
            password,
            params.port,
            options,
        ))
    }

    /// `getScheme()`.
    pub fn get_scheme(&self) -> &str {
        &self.scheme
    }

    /// `getHost()`.
    pub fn get_host(&self) -> &str {
        &self.host
    }

    /// `getUser()`.
    pub fn get_user(&self) -> Option<&str> {
        self.user.as_deref()
    }

    /// `getPassword()`.
    pub fn get_password(&self) -> Option<&str> {
        self.password.as_deref()
    }

    /// `getPort($default)`.
    pub fn get_port(&self, default: Option<i64>) -> Option<i64> {
        self.port.or(default)
    }

    /// `getOption($key, $default)`: `$this->options[$key] ?? $default`.
    pub fn get_option(&self, key: &str, default: Value) -> Value {
        match self.options.get(&Key::from(key)) {
            Some(value) if !value.is_null() => value.clone(),
            _ => default,
        }
    }

    /// `getBooleanOption($key, $default)`: `filter_var(...,
    /// FILTER_VALIDATE_BOOLEAN)`.
    pub fn get_boolean_option(&self, key: &str, default: bool) -> bool {
        let value = self.get_option(key, Value::Bool(default));
        // filter_var() of a scalar or array the filter takes: never refused
        php_value::filter::filter_var(
            &value,
            php_value::filter::FILTER_VALIDATE_BOOLEAN,
            &Value::Null,
        )
        .is_ok_and(|v| v.is_truthy())
    }

    /// The options (`$options`).
    pub fn options(&self) -> &PhpArray {
        &self.options
    }
}
