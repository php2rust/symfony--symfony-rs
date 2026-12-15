//! Port of Symfony\Component\Security\Http\AccessToken\OAuth2\Oauth2TokenHandler.php:
//! the user of an access token, from the authorization server's
//! introspection endpoint (RFC 7662).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessToken/OAuth2/Oauth2TokenHandler.php

use std::sync::Arc;

use php_value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php_value::filter::{FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, filter_var};
use php_value::{Key, PhpArray, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_http_client::contracts::HttpClientInterface;
use symfony_security_core::Error;
use symfony_security_core::exception::Class;
use symfony_security_core::user::oauth2_user::OAuth2User;
use symfony_string::{AbstractString, u};

use crate::access_token::AccessTokenHandlerInterface;
use crate::access_token::cas::cas2_handler::client_error;
use crate::authenticator::passport::badge::UserBadge;

/// `final class Oauth2TokenHandler` (`@internal`).
pub struct Oauth2TokenHandler {
    client: Arc<dyn HttpClientInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

fn bad_credentials(message: &str) -> Error {
    Error::new(Class::BadCredentials, message)
}

/// `$claims[$name] ?? null`.
fn claim(claims: &PhpArray, name: &str) -> Value {
    claims.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

impl Oauth2TokenHandler {
    /// `new Oauth2TokenHandler($client, $logger)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self { client, logger }
    }

    /// The `try` block of `getUserBadgeFrom()`.
    fn introspect(&self, access_token: &str) -> Result<UserBadge, Error> {
        let mut body = PhpArray::new();
        body.insert("token", Value::from(access_token));
        body.insert("token_type_hint", Value::from("access_token"));
        let mut options = PhpArray::new();
        options.insert("body", Value::Array(body));
        options.insert("max_redirects", Value::Int(0));
        let claims = self
            .client
            .request("POST", b"", options)
            .and_then(|response| response.to_array(true))
            .map_err(|e| client_error(&e))?;

        let sub = claim(&claims, "sub");
        let username = claim(&claims, "username");
        if !sub.is_truthy() && !username.is_truthy() {
            return Err(bad_credentials(
                "\"sub\" and \"username\" claims not found on the authorization server response. At least one is required.",
            ));
        }
        if !matches!(claim(&claims, "active"), Value::Bool(true)) {
            return Err(bad_credentials(
                "The claim \"active\" was not found on the authorization server response or is set to false.",
            ));
        }

        let identifier = if matches!(sub, Value::Null) {
            username
        } else {
            sub
        };
        let identifier = php_value::ops::to_string(&identifier).map_err(Error::thrown)?;
        let loader_claims = claims.clone();
        UserBadge::new(
            &identifier.to_string_lossy(),
            Some(Arc::new(move |_: &str, _: Option<&PhpArray>| {
                create_user(&loader_claims).map(|user| Some(user.into_ref()))
            })),
            Some(claims),
            None,
        )
    }
}

/// `createUser($claims)`.
fn create_user(claims: &PhpArray) -> Result<OAuth2User, Error> {
    let mut camel = PhpArray::new();
    for (name, value) in claims.iter() {
        if matches!(value, Value::Null) || matches!(value, Value::String(s) if s.is_empty()) {
            continue;
        }
        let name = match name {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        let name = u(&name)
            .camel()
            .map_err(|e| Error::php("InvalidArgumentException", e.to_string()))?;
        camel.insert(name.as_str(), value.clone());
    }

    if let Some(updated_at) = camel.get(&Key::from("updatedAt")).cloned() {
        let timestamp = match &updated_at {
            Value::Int(i) => *i,
            #[expect(
                clippy::cast_possible_truncation,
                reason = "PHP's int parameter coercion of a float"
            )]
            Value::Float(f) if f.fract() == 0.0 => *f as i64,
            Value::String(s) if s.to_string_lossy().trim().parse::<i64>().is_ok() => s
                .to_string_lossy()
                .trim()
                .parse::<i64>()
                .unwrap_or_default(),
            other => {
                return Err(Error::php(
                    "TypeError",
                    format!(
                        "DateTimeImmutable::setTimestamp(): Argument #1 ($timestamp) must be of type int, {} given",
                        other.debug_type()
                    ),
                ));
            }
        };
        let date = DateTimeImmutable::from_timestamp(timestamp, 0, date_default_timezone_get());
        camel.insert("updatedAt", date.object());
    }

    // a string "false" would cast to true, so only a recognizable boolean
    // is kept, and any other value is dropped rather than turned into a
    // verified flag
    for flag in ["emailVerified", "phoneNumberVerified"] {
        let Some(value) = camel.get(&Key::from(flag)).cloned() else {
            continue;
        };
        let filtered = filter_var(
            &value,
            FILTER_VALIDATE_BOOL,
            &Value::Int(FILTER_NULL_ON_FAILURE),
        )
        .map_err(|e| Error::php("ValueError", e.to_string()))?;
        if matches!(filtered, Value::Null) {
            camel.remove(&Key::from(flag));
        } else {
            camel.insert(flag, filtered);
        }
    }

    OAuth2User::new(&camel)
}

impl AccessTokenHandlerInterface for Oauth2TokenHandler {
    fn get_user_badge_from(&self, access_token: &str) -> Result<UserBadge, Error> {
        self.introspect(access_token).map_err(|e| {
            if let Some(logger) = &self.logger {
                logger.error(
                    "An error occurred on the authorization server.",
                    vec![
                        ("error".to_owned(), ContextValue::from(e.message.as_str())),
                        (
                            "exception".to_owned(),
                            ContextValue::Exception(Arc::new(e.clone())),
                        ),
                    ],
                );
            }
            bad_credentials("Invalid credentials.")
                .with_code(e.code)
                .with_previous(e)
        })
    }
}
