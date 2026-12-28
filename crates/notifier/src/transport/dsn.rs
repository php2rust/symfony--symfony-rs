//! Port of symfony/notifier Transport/Dsn.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/Dsn.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::{Error, Result};

/// `final class Dsn`.
#[derive(Debug, Clone, PartialEq)]
#[expect(clippy::struct_field_names, reason = "upstream's property name")]
pub struct Dsn {
    scheme: String,
    host: String,
    user: Option<String>,
    password: Option<String>,
    port: Option<i64>,
    path: Option<String>,
    options: PhpArray,
    original_dsn: String,
}

fn text(part: &[u8]) -> String {
    String::from_utf8_lossy(part).into_owned()
}

impl Dsn {
    /// `new Dsn($dsn)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a DSN `parse_url()` refuses, or one
    /// without a scheme or a host.
    pub fn new(dsn: &str) -> Result<Self> {
        let Some(params) = php2rs_compatibility_tools::value::url::parse_url(dsn.as_bytes()) else {
            return Err(Error::invalid_argument("The notifier DSN is invalid."));
        };
        let Some(scheme) = params.scheme.as_deref().map(text) else {
            return Err(Error::invalid_argument(
                "The notifier DSN must contain a scheme.",
            ));
        };
        let Some(host) = params.host.as_deref().map(text) else {
            return Err(Error::invalid_argument(
                "The notifier DSN must contain a host (use \"default\" by default).",
            ));
        };
        let decoded = |part: Option<&Vec<u8>>| {
            part.filter(|b| !b.is_empty()).map(|b| {
                String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurldecode(b))
                    .into_owned()
            })
        };
        Ok(Self {
            scheme,
            host,
            user: decoded(params.user.as_ref()),
            password: decoded(params.pass.as_ref()),
            port: params.port,
            path: params.path.as_deref().map(text),
            options: php2rs_compatibility_tools::value::vars::parse_str(
                &params.query.unwrap_or_default(),
            ),
            original_dsn: dsn.to_owned(),
        })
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

    /// `getOption($key)` as a `?string` (an array option is `None`).
    pub fn get_string_option(&self, key: &str) -> Option<String> {
        match self.options.get(&Key::from(key)) {
            Some(Value::Null | Value::Array(_)) | None => None,
            Some(value) => value
                .to_php_string()
                .map(|value| value.to_string_lossy().into_owned()),
        }
    }

    /// `getRequiredOption($key)`.
    ///
    /// # Errors
    ///
    /// `MissingRequiredOptionException` when the option is missing or
    /// blank.
    pub fn get_required_option(&self, key: &str) -> Result<Value> {
        let value = self.options.get(&Key::from(key));
        let blank = value.is_none_or(|v| {
            v.to_php_string().is_none_or(|s| {
                s.to_string_lossy()
                    .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                    .is_empty()
            })
        });
        match value {
            Some(value) if !blank => Ok(value.clone()),
            _ => Err(Error::missing_required_option(key, None)),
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
        symfony_deprecation_contracts::trigger_deprecation(b"symfony/notifier", b"8.2", &message);
        false
    }

    /// `getOptions()`.
    pub fn get_options(&self) -> &PhpArray {
        &self.options
    }

    /// `getPath()`.
    pub fn get_path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// `getOriginalDsn()`.
    pub fn get_original_dsn(&self) -> &str {
        &self.original_dsn
    }
}
