//! Port of Symfony\Component\Security\Http\RememberMe\RememberMeDetails.php:
//! the user identifier, expiry and value a remember-me cookie carries.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http RememberMe/RememberMeDetails.php

use std::fmt;

use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_INT, filter_var};
use php2rs_compatibility_tools::value::{Value, base64, php_array};
use symfony_security_core::Error;
use symfony_security_core::authentication::remember_me::PersistentTokenInterface;
use symfony_security_core::exception::Class;

/// `RememberMeDetails::COOKIE_DELIMITER`.
pub const COOKIE_DELIMITER: char = ':';

/// `class RememberMeDetails`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RememberMeDetails {
    user_identifier: String,
    expires: i64,
    value: String,
}

impl RememberMeDetails {
    /// `new RememberMeDetails($userIdentifier, $expires, $value)`.
    pub fn new(user_identifier: &str, expires: i64, value: &str) -> Self {
        Self {
            user_identifier: user_identifier.to_owned(),
            expires,
            value: value.to_owned(),
        }
    }

    /// `fromRawCookie($rawCookie)`: the details of a cookie value, plain or
    /// base64 encoded (with or without the legacy user class in front).
    ///
    /// # Errors
    ///
    /// `AuthenticationException` for invalid data.
    pub fn from_raw_cookie(raw_cookie: &str) -> Result<Self, Error> {
        let decoded;
        let raw_cookie = if raw_cookie.contains(COOKIE_DELIMITER) {
            raw_cookie
        } else {
            decoded = String::from_utf8_lossy(&base64::decode(raw_cookie.as_bytes())).into_owned();
            decoded.as_str()
        };

        let cookie_parts: Vec<&str> = raw_cookie.splitn(4, COOKIE_DELIMITER).collect();
        let [_, user_identifier, expires, value] = cookie_parts[..] else {
            return Err(Error::new(
                Class::Authentication,
                "The cookie contains invalid data.",
            ));
        };

        let user_identifier = user_identifier
            .chars()
            .map(|c| match c {
                '-' => '+',
                '_' => '/',
                '~' => '=',
                c => c,
            })
            .collect::<String>();
        let Some(user_identifier) = base64::decode_strict(user_identifier.as_bytes()) else {
            return Err(Error::new(
                Class::Authentication,
                "The user identifier contains a character from outside the base64 alphabet.",
            ));
        };

        let Ok(Value::Int(expires)) = filter_var(
            &Value::from(expires),
            FILTER_VALIDATE_INT,
            &Value::Array(php_array!["options" => php_array!["min_range" => 0]]),
        ) else {
            return Err(Error::new(
                Class::Authentication,
                "The cookie contains invalid data.",
            ));
        };

        Ok(Self::new(
            &String::from_utf8_lossy(&user_identifier),
            expires,
            value,
        ))
    }

    /// `static::fromRawCookie($rawCookie)` on a subclass: the details as
    /// `T`.
    ///
    /// # Errors
    ///
    /// As [`Self::from_raw_cookie`].
    pub fn from_raw_cookie_as<T: From<Self>>(raw_cookie: &str) -> Result<T, Error> {
        Self::from_raw_cookie(raw_cookie).map(T::from)
    }

    /// `fromPersistentToken($token, $expires)`.
    pub fn from_persistent_token(token: &dyn PersistentTokenInterface, expires: i64) -> Self {
        Self::new(
            token.get_user_identifier(),
            expires,
            &format!("{}:{}", token.get_series(), token.get_token_value()),
        )
    }

    /// `static::fromPersistentToken($token, $expires)` on a subclass.
    pub fn from_persistent_token_as<T: From<Self>>(
        token: &dyn PersistentTokenInterface,
        expires: i64,
    ) -> T {
        T::from(Self::from_persistent_token(token, expires))
    }

    /// `withValue($value)`: a copy with another value.
    #[must_use]
    pub fn with_value(&self, value: &str) -> Self {
        Self {
            value: value.to_owned(),
            ..self.clone()
        }
    }

    /// `getUserIdentifier()`.
    pub fn get_user_identifier(&self) -> &str {
        &self.user_identifier
    }

    /// `getExpires()`.
    pub fn get_expires(&self) -> i64 {
        self.expires
    }

    /// `getValue()`.
    pub fn get_value(&self) -> &str {
        &self.value
    }

    /// `RememberMeDetails::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Security\\Http\\RememberMe\\RememberMeDetails";
}

/// `toString()`: the cookie value. The user identifier is encoded because
/// it might contain the delimiter; the other values are assumed not to.
impl fmt::Display for RememberMeDetails {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let user_identifier: String = base64::encode(self.user_identifier.as_bytes())
            .chars()
            .map(|c| match c {
                '+' => '-',
                '/' => '_',
                '=' => '~',
                c => c,
            })
            .collect();
        write!(
            f,
            "{COOKIE_DELIMITER}{user_identifier}{COOKIE_DELIMITER}{}{COOKIE_DELIMITER}{}",
            self.expires, self.value
        )
    }
}
