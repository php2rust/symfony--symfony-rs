//! Port of Symfony\Component\Security\Http\RateLimiter\DefaultLoginRateLimiter.php:
//! a default login throttling limiter.
//!
//! This limiter prevents breadth-first attacks by enforcing a limit on
//! username+IP and a (higher) limit on IP.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http RateLimiter/DefaultLoginRateLimiter.php

use std::fmt;
use std::sync::Arc;

use hmac::{Hmac, KeyInit, Mac};
use php_value::{PhpString, Value, base64};
use sha2::Sha256;
use symfony_http_foundation::rate_limiter::{AbstractRequestRateLimiter, Error};
use symfony_http_foundation::request::Request;
use symfony_rate_limiter::{LimiterInterface, RateLimiterFactory, RateLimiterFactoryInterface};
use symfony_security_core::Error as SecurityError;
use symfony_security_core::exception::Class;

use crate::security_request_attributes::SecurityRequestAttributes;

/// `final class DefaultLoginRateLimiter extends
/// AbstractRequestRateLimiter`.
pub struct DefaultLoginRateLimiter {
    global_factory: RateLimiterFactory,
    local_factory: RateLimiterFactory,
    secret: Vec<u8>,
}

impl fmt::Debug for DefaultLoginRateLimiter {
    /// `#[\SensitiveParameter]`: the secret is not shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DefaultLoginRateLimiter")
            .field("global_factory", &self.global_factory)
            .field("local_factory", &self.local_factory)
            .finish_non_exhaustive()
    }
}

impl DefaultLoginRateLimiter {
    /// `new DefaultLoginRateLimiter($globalFactory, $localFactory,
    /// $secret)`: the secret hashes the IP address and the username.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty secret (or `"0"`).
    pub fn new(
        global_factory: RateLimiterFactory,
        local_factory: RateLimiterFactory,
        secret: &str,
    ) -> Result<Self, SecurityError> {
        // `!$secret`.
        if secret.is_empty() || secret == "0" {
            return Err(SecurityError::new(
                Class::InvalidArgument,
                "A non-empty secret is required.",
            ));
        }

        Ok(Self {
            global_factory,
            local_factory,
            secret: secret.as_bytes().to_vec(),
        })
    }

    /// `createLocalLimiter($request)`.
    fn create_local_limiter(
        &self,
        request: &mut Request,
    ) -> Result<Arc<dyn LimiterInterface>, Error> {
        let username = request
            .attributes()
            .get(SecurityRequestAttributes::LAST_USERNAME, Value::from(""));
        let username = username
            .to_php_string()
            .unwrap_or_else(|| PhpString::new(Vec::new()));
        // `preg_match('//u', $username) ? mb_strtolower($username, 'UTF-8')
        // : strtolower($username)`.
        let mut data = match username.to_str() {
            Some(text) => text.to_lowercase().into_bytes(),
            None => username.as_bytes().to_ascii_lowercase(),
        };
        data.push(b'-');
        data.extend_from_slice(client_ip(request)?.as_bytes());

        Ok(self.local_factory.create(Some(&self.hash(&data)))?)
    }

    /// `hash($data)`.
    fn hash(&self, data: &[u8]) -> String {
        let digest = match <Hmac<Sha256> as KeyInit>::new_from_slice(&self.secret) {
            Ok(mut mac) => {
                mac.update(data);
                mac.finalize().into_bytes().to_vec()
            }
            // HMAC takes keys of any length.
            Err(_) => Vec::new(),
        };

        base64::encode(&digest)
            .chars()
            .take(8)
            .map(|c| match c {
                '/' => '.',
                '+' => '_',
                other => other,
            })
            .collect()
    }
}

/// `$request->getClientIp()`, `''` for none.
fn client_ip(request: &mut Request) -> Result<PhpString, Error> {
    Ok(request
        .get_client_ip()?
        .unwrap_or_else(|| PhpString::new(Vec::new())))
}

impl AbstractRequestRateLimiter for DefaultLoginRateLimiter {
    fn get_limiters(&self, request: &mut Request) -> Result<Vec<Arc<dyn LimiterInterface>>, Error> {
        let ip = client_ip(request)?;
        Ok(vec![
            self.global_factory
                .create(Some(&self.hash(ip.as_bytes())))?,
            self.create_local_limiter(request)?,
        ])
    }

    /// `reset($request)`: clears the username+IP limit only.
    ///
    /// The IP limit bounds how many usernames a single client may try, so
    /// it must survive the successful login of any one of them.
    fn reset_limiters(&self, request: &mut Request) -> Result<(), Error> {
        self.create_local_limiter(request)?.reset()?;
        Ok(())
    }
}
