//! Port of Symfony\Component\Security\Http\Authenticator\X509Authenticator.php:
//! the user of a client certificate, from the server variables the web
//! server sets.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/X509Authenticator.php

use std::sync::Arc;

use php_pcre::Pcre;
use php_value::Value;
use psr_log::LoggerInterface;
use symfony_http_foundation::request::Request;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::exception::Class;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::abstract_pre_authenticated_authenticator::{
    AbstractPreAuthenticatedAuthenticator, pre_authenticated_authenticator,
};

/// `X509Authenticator::class`.
pub const CLASS: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\X509Authenticator";

/// `class X509Authenticator extends AbstractPreAuthenticatedAuthenticator`.
pub struct X509Authenticator {
    parent: AbstractPreAuthenticatedAuthenticator,
    user_key: String,
    credentials_key: String,
    credential_user_identifier: String,
}

/// The constructor's optional arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X509Keys {
    /// `$userKey` (`SSL_CLIENT_S_DN_Email`).
    pub user_key: String,
    /// `$credentialsKey` (`SSL_CLIENT_S_DN`).
    pub credentials_key: String,
    /// `$credentialUserIdentifier` (`emailAddress`).
    pub credential_user_identifier: String,
}

impl Default for X509Keys {
    fn default() -> Self {
        Self {
            user_key: "SSL_CLIENT_S_DN_Email".to_owned(),
            credentials_key: "SSL_CLIENT_S_DN".to_owned(),
            credential_user_identifier: "emailAddress".to_owned(),
        }
    }
}

impl X509Authenticator {
    /// `new X509Authenticator($userProvider, $tokenStorage, $firewallName,
    /// $userKey, $credentialsKey, $logger, $credentialUserIdentifier)`.
    pub fn new(
        user_provider: Arc<dyn UserProviderInterface>,
        token_storage: Arc<dyn TokenStorageInterface>,
        firewall_name: &str,
        keys: X509Keys,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            parent: AbstractPreAuthenticatedAuthenticator::new(
                CLASS,
                user_provider,
                token_storage,
                firewall_name,
                logger,
            ),
            user_key: keys.user_key,
            credentials_key: keys.credentials_key,
            credential_user_identifier: keys.credential_user_identifier,
        }
    }

    /// `extractUsername($request)`.
    ///
    /// # Errors
    ///
    /// `BadCredentialsException` when neither the user key nor a matching
    /// credentials entry is set.
    pub fn extract_username(&self, request: &mut Request) -> Result<Option<String>, Error> {
        let server = request.server();
        let mut username = None;
        if server.has(&self.user_key) {
            username = server
                .get(&self.user_key, Value::Null)
                .to_php_string()
                .map(|v| v.to_string_lossy().into_owned());
        } else if server.has(&self.credentials_key) {
            let pattern = if self.credential_user_identifier == "emailAddress" {
                b"#(?:^|[,/])\\s*(?:emailAddress|1\\.2\\.840\\.113549\\.1\\.9\\.1)=([^,/@]++@[^,/]++)#".to_vec()
            } else {
                let mut pattern = b"#(?:^|[,/])\\s*".to_vec();
                pattern.extend(php_pcre::preg_quote(
                    self.credential_user_identifier.as_bytes(),
                    Some(b'#'),
                ));
                pattern.extend_from_slice(b"=([^,/]++)#");
                pattern
            };
            let subject = server
                .get(&self.credentials_key, Value::Null)
                .to_php_string()
                .unwrap_or_default();
            let regex = Pcre::new(&pattern)
                .map_err(|e| Error::php("RuntimeException", format!("{e:?}")))?;
            if let Ok(Some(groups)) = regex.captures_from(subject.as_bytes(), 0)
                && let Some(Some((start, end))) = groups.get(1).copied()
            {
                username = Some(
                    String::from_utf8_lossy(&subject.as_bytes()[start..end])
                        .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                        .to_owned(),
                );
            }
        }

        let Some(username) = username else {
            return Err(Error::new(
                Class::BadCredentials,
                format!(
                    "SSL credentials not found: \"{}\", \"{}\".",
                    self.user_key, self.credentials_key
                ),
            ));
        };

        Ok(Some(username))
    }
}

pre_authenticated_authenticator!(X509Authenticator);
