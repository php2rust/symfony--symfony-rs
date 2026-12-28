//! Port of Symfony\Component\Security\Http\RateLimiter\DefaultLoginRateLimiter.php:
//! a default login throttling limiter.
//!
//! This limiter prevents breadth-first attacks by enforcing a limit on
//! username+IP and a (higher) limit on IP.
//!
//! Usernames are trimmed and case-folded, and their accents, invisible and
//! control characters are removed, so that their variants share the same
//! limit. PHP needs the intl and mbstring extensions for this; here, it is
//! always done.
//!
//! IPv6 clients are limited by their /64 network, since a client commonly
//! gets a whole /64 network.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http RateLimiter/DefaultLoginRateLimiter.php

use std::fmt;
use std::net::Ipv6Addr;
use std::sync::{Arc, LazyLock};

use hmac::{Hmac, KeyInit, Mac};
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::string::trim;
use php2rs_compatibility_tools::value::{PhpString, Value, base64};
use sha2::Sha256;
use symfony_http_foundation::rate_limiter::{AbstractRequestRateLimiter, Error};
use symfony_http_foundation::request::Request;
use symfony_rate_limiter::{LimiterInterface, RateLimiterFactoryInterface};
use symfony_security_core::Error as SecurityError;
use symfony_security_core::exception::Class;
use symfony_string::intl::{self, Form};
use symfony_string::mb;

use crate::security_request_attributes::SecurityRequestAttributes;

/// `final class DefaultLoginRateLimiter extends
/// AbstractRequestRateLimiter`.
pub struct DefaultLoginRateLimiter {
    global_factory: Arc<dyn RateLimiterFactoryInterface>,
    local_factory: Arc<dyn RateLimiterFactoryInterface>,
    secret: Vec<u8>,
}

impl fmt::Debug for DefaultLoginRateLimiter {
    /// `#[\SensitiveParameter]`: the secret is not shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DefaultLoginRateLimiter")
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
        global_factory: Arc<dyn RateLimiterFactoryInterface>,
        local_factory: Arc<dyn RateLimiterFactoryInterface>,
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

    /// `createGlobalLimiter($request)`.
    fn create_global_limiter(
        &self,
        request: &mut Request,
    ) -> Result<Arc<dyn LimiterInterface>, Error> {
        Ok(self
            .global_factory
            .create(Some(&self.hash(&client_network(request)?)))?)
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
        let mut data = canonical_username(&username);
        data.push(b'-');
        data.extend(client_network(request)?);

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

/// `/[\p{Mn}\p{Me}\p{Cf}\p{Cc}]++/u`: accents, invisible and control
/// characters.
static INVISIBLE: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(b"/[\\p{Mn}\\p{Me}\\p{Cf}\\p{Cc}]++/u").ok());

/// The username as the limiter counts it.
fn canonical_username(username: &PhpString) -> Vec<u8> {
    let Some(text) = username.to_str() else {
        return trim(username.as_bytes()).to_ascii_lowercase();
    };
    let folded = mb::fold(&intl::normalize(text, Form::Nfkd)).into_bytes();
    let visible = INVISIBLE
        .as_ref()
        .and_then(|invisible| invisible.replace(&folded, b"").ok())
        .unwrap_or_default();
    trim(&visible).to_vec()
}

/// `getClientNetwork($request)`: the client's address, or the /64 network of
/// an IPv6 one.
fn client_network(request: &mut Request) -> Result<Vec<u8>, Error> {
    let ip = request
        .get_client_ip()?
        .unwrap_or_else(|| PhpString::new(Vec::new()));

    Ok(
        match ip.to_str().and_then(|ip| ip.parse::<Ipv6Addr>().ok()) {
            Some(address) if address.to_ipv4_mapped().is_none() => {
                let network = Ipv6Addr::from_bits(address.to_bits() >> 64 << 64);
                format!("{network}/64").into_bytes()
            }
            _ => ip.as_bytes().to_vec(),
        },
    )
}

impl AbstractRequestRateLimiter for DefaultLoginRateLimiter {
    fn get_limiters(&self, request: &mut Request) -> Result<Vec<Arc<dyn LimiterInterface>>, Error> {
        Ok(vec![
            self.create_global_limiter(request)?,
            self.create_local_limiter(request)?,
        ])
    }

    /// `reset($request)`: clears the username+IP limit, and gives back the
    /// token that the successful login took from the IP limit.
    ///
    /// The IP limit bounds how many usernames a single client may try, so
    /// it must survive the successful login of any one of them.
    fn reset_limiters(&self, request: &mut Request) -> Result<(), Error> {
        self.create_local_limiter(request)?.reset()?;
        self.create_global_limiter(request)?.consume(-1)?;
        Ok(())
    }
}
