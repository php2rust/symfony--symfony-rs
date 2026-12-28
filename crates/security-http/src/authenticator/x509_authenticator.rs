//! Port of Symfony\Component\Security\Http\Authenticator\X509Authenticator.php:
//! the user of a client certificate, from the server variables the web
//! server sets.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/X509Authenticator.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::Value;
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
        } else if let Value::String(dn) = server.get(&self.credentials_key, Value::Null) {
            username = self.extract_username_from_dn(dn.as_bytes())?;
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

    /// `extractUsernameFromDn($dn)`.
    fn extract_username_from_dn(&self, dn: &[u8]) -> Result<Option<String>, Error> {
        let (attribute, value): (Vec<u8>, &[u8]) =
            if self.credential_user_identifier == "emailAddress" {
                (
                    b"(?:emailAddress|1\\.2\\.840\\.113549\\.1\\.9\\.1)".to_vec(),
                    b"[^,/@]++@[^,/]++",
                )
            } else {
                (
                    php2rs_compatibility_tools::regex::preg_quote(
                        self.credential_user_identifier.as_bytes(),
                        Some(b'#'),
                    ),
                    b"[^,/]++",
                )
            };

        let rdns = split_dn(dn);

        // In the legacy format, some servers don't escape slashes inside
        // values, so a DN that contains the attribute twice can't be trusted
        if dn.starts_with(b"/") {
            let regex = compile(&[b"#", &attribute, b"=#"])?;
            let joined = rdns.join(&b',');
            let mut at = 0;
            let mut count = 0;
            while let Ok(Some(groups)) = regex.captures_from(&joined, at) {
                let Some((_, end)) = groups.first().copied().flatten() else {
                    break;
                };
                count += 1;
                at = end;
            }
            if count > 1 {
                return Ok(None);
            }
        }

        let regex = compile(&[b"#^\\s*", &attribute, b"=(", value, b")$#D"])?;
        for rdn in &rdns {
            if let Ok(Some(groups)) = regex.captures_from(rdn, 0)
                && let Some((start, end)) = groups.get(1).copied().flatten()
            {
                return Ok(Some(
                    String::from_utf8_lossy(php2rs_compatibility_tools::value::string::trim(
                        &rdn[start..end],
                    ))
                    .into_owned(),
                ));
            }
        }

        Ok(None)
    }
}

fn compile(parts: &[&[u8]]) -> Result<Pcre, Error> {
    Pcre::new(&parts.concat()).map_err(|e| Error::php("RuntimeException", format!("{e:?}")))
}

/// The byte `\HH` stands for, when two hexadecimal digits come first.
fn hex_byte(bytes: &[u8]) -> Option<u8> {
    let digit = |i: usize| {
        bytes
            .get(i)
            .and_then(|b| char::from(*b).to_digit(16))
            .and_then(|d| u8::try_from(d).ok())
    };
    Some(digit(0)? * 16 + digit(1)?)
}

/// `splitDn($dn)`: a serialized DN split into its RDNs, each of them
/// unescaped.
///
/// RFC 2253, used by Apache and nginx by default, separates RDNs with commas
/// and escapes special characters inside values with a backslash or as `\HH`.
/// It also allows quoting values instead, as OpenSSL does with
/// `XN_FLAG_ONELINE`.
///
/// `X509_NAME_oneline()`, used by Apache's `LegacyDNStringFormat` and by
/// nginx's `$ssl_client_s_dn_legacy`, prefixes the DN with a slash and
/// separates RDNs with slashes. It escapes non-printable bytes as `\xHH` and,
/// since OpenSSL 3, slashes and plus signs as `\/` and `\+`. It never escapes
/// a backslash, so any other backslash is a literal one. Older OpenSSL
/// versions leave slashes inside values bare, which makes their output
/// ambiguous: no parser can tell such a slash from a separator.
///
/// Splitting happens on unescaped separators only, and each RDN is unescaped
/// afterwards, so that a separator inside a value can never pose as a
/// boundary.
fn split_dn(dn: &[u8]) -> Vec<Vec<u8>> {
    let legacy = dn.starts_with(b"/");
    let separator = if legacy { b'/' } else { b',' };
    let mut rdns = Vec::new();
    let mut rdn = Vec::new();
    let mut quoted = false;
    let mut rest = if legacy { &dn[1..] } else { dn };

    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        match (byte, after.first()) {
            _ if byte == separator && !quoted => rdns.push(std::mem::take(&mut rdn)),
            (b'"', _) if !legacy => quoted = !quoted,
            (b'\\', Some(&next)) if !legacy => {
                if let Some(escaped) = hex_byte(after) {
                    rdn.push(escaped);
                    rest = &after[2..];
                } else {
                    rdn.push(next);
                    rest = &after[1..];
                }
            }
            (b'\\', Some(&next)) => {
                if next == b'x'
                    && let Some(escaped) = hex_byte(&after[1..])
                {
                    rdn.push(escaped);
                    rest = &after[3..];
                } else if matches!(next, b'/' | b'+') {
                    rdn.push(next);
                    rest = &after[1..];
                } else {
                    rdn.push(byte);
                }
            }
            _ => rdn.push(byte),
        }
    }
    rdns.push(rdn);

    rdns
}

#[cfg(test)]
mod tests;

pre_authenticated_authenticator!(X509Authenticator);
