//! Port of Symfony\Component\Mailer\Transport\Dsn.php: a transport DSN
//! (`scheme://user:pass@host:port?options`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Dsn.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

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
        let Some(params) = php2rs_compatibility_tools::value::url::parse_url(dsn.as_bytes()) else {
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
            part.as_ref().filter(|b| !b.is_empty()).map(|b| {
                String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurldecode(b))
                    .into_owned()
            })
        };
        let user = decoded(&params.user);
        let password = decoded(&params.pass);
        let query = params.query.unwrap_or_default();
        let options = php2rs_compatibility_tools::value::vars::parse_str(&query);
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
    /// FILTER_VALIDATE_BOOLEAN)`; a value that is not a boolean is `false`,
    /// which is deprecated since Symfony 8.2.
    pub fn get_boolean_option(&self, key: &str, default: bool) -> bool {
        let value = self.get_option(key, Value::Bool(default));
        let boolean = php2rs_compatibility_tools::value::filter::filter_var(
            &value,
            php2rs_compatibility_tools::value::filter::FILTER_VALIDATE_BOOLEAN,
            &Value::Int(php2rs_compatibility_tools::value::filter::FILTER_NULL_ON_FAILURE),
        );
        if let Ok(Value::Bool(boolean)) = boolean {
            return boolean;
        }
        let mut message = b"Value \"".to_vec();
        match &value {
            Value::String(text) => message.extend_from_slice(text.as_bytes()),
            other => message.extend_from_slice(other.debug_type().as_bytes()),
        }
        message.extend_from_slice(
            format!(
                "\" of the \"{key}\" DSN option is not a boolean; reading it as false is deprecated and will throw in 9.0."
            )
            .as_bytes(),
        );
        symfony_deprecation_contracts::trigger_deprecation(b"symfony/mailer", b"8.2", &message);
        false
    }

    /// The options (`$options`).
    pub fn options(&self) -> &PhpArray {
        &self.options
    }
}
