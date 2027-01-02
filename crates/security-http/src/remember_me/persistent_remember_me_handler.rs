//! Port of Symfony\Component\Security\Http\RememberMe\PersistentRememberMeHandler.php:
//! remember-me cookies backed by tokens kept on the server, renewed at
//! each use, and optionally bound to the user's properties.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http RememberMe/PersistentRememberMeHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php2rs_compatibility_tools::value::{Key, Value, base64};
use psr_log::LoggerInterface;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_property_access::{PropertyAccess, PropertyAccessorInterface};
use symfony_security_core::Error;
use symfony_security_core::authentication::remember_me::{
    PersistentToken, PersistentTokenRef, TokenProviderInterface, TokenVerifierInterface,
};
use symfony_security_core::exception::Class;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_interface::user_value;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::{
    AbstractRememberMeHandler, RememberMeDetails, RememberMeHandlerInterface, RememberMeOptions,
};

/// A shared property accessor.
pub type PropertyAccessorRef = Arc<dyn PropertyAccessorInterface + Send + Sync>;

/// Separates the random part of a token value from the digest of its realm
/// and of the signature properties of the user.
///
/// Token values are base64 encoded, so they never contain this character: a
/// stored value without it was written before the realm and the properties
/// were bound to the token.
const DIGEST_SEPARATOR: char = '.';

/// Where the handler finds its token verifier.
enum Verifier {
    None,
    /// The token provider is a verifier too.
    Provider,
    Own(Arc<dyn TokenVerifierInterface>),
}

/// `final class PersistentRememberMeHandler extends
/// AbstractRememberMeHandler`.
pub struct PersistentRememberMeHandler {
    parent: AbstractRememberMeHandler,
    token_provider: Arc<dyn TokenProviderInterface>,
    token_verifier: Verifier,
    signature_properties: Option<Vec<String>>,
    property_accessor: PropertyAccessorRef,
    realm: Option<String>,
}

/// `random_bytes($length)`.
fn random_bytes(length: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).map_err(|e| {
        Error::php(
            "Random\\RandomException",
            format!("Cannot gather sufficient random data: {e}"),
        )
    })?;
    Ok(bytes)
}

/// `strtr(base64_encode($bytes), '+/=', '-_~')`.
fn url_safe_base64(bytes: &[u8]) -> String {
    base64::encode(bytes)
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            '=' => '~',
            c => c,
        })
        .collect()
}

/// `strtr(base64_encode(substr($digest, 0, 24)), '+/', '-_')`: 24 bytes keep
/// the token value within the 88 characters of the documented
/// `rememberme_token.value` column.
fn short_digest(digest: Sha256) -> String {
    base64::encode(&digest.finalize()[..24])
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect()
}

/// `hashRealm()`.
fn hash_realm(realm: &str) -> String {
    short_digest(
        Sha256::new()
            .chain_update(b"realm:")
            .chain_update(base64::encode(realm.as_bytes())),
    )
}

/// `hash_equals($known, $user)`.
fn hash_equals(known: &str, user: &str) -> bool {
    known.len() == user.len() && bool::from(known.as_bytes().ct_eq(user.as_bytes()))
}

/// `$value->format('c')` of a `DateTimeImmutable` or `DateTime`.
fn date_format_c(object: &dyn php2rs_compatibility_tools::value::PhpObject) -> Option<String> {
    use php2rs_compatibility_tools::value::datetime::DateTime;
    if let Some(date) = object.downcast_ref::<DateTimeImmutable>() {
        return Some(date.format("c"));
    }
    object
        .downcast_ref::<DateTime>()
        .map(|date| date.format("c"))
}

/// `getDigest($tokenValue)`: the digest of a token value that has the format
/// written by this class (`{^[A-Za-z0-9_-]{44}(?:\.([A-Za-z0-9_-]{32}))?$}D`),
/// or `None` for any other value. The digest is empty when the value was
/// written without one.
fn get_digest(token_value: &str) -> Option<&str> {
    let is_url_safe_base64 = |part: &str, length: usize| {
        part.len() == length
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    };
    let (value, digest) = token_value
        .split_once(DIGEST_SEPARATOR)
        .map_or((token_value, None), |(value, digest)| (value, Some(digest)));
    if !is_url_safe_base64(value, 44) || digest.is_some_and(|d| !is_url_safe_base64(d, 32)) {
        return None;
    }

    Some(digest.unwrap_or_default())
}

fn property_error(e: &symfony_property_access::exception::Error) -> Error {
    Error::thrown(e.to_thrown())
}

impl PersistentRememberMeHandler {
    /// `new PersistentRememberMeHandler($tokenProvider, $userProvider,
    /// $requestStack, $options, $logger, $tokenVerifier,
    /// $signatureProperties, $propertyAccessor, $realm)`; without a verifier,
    /// a provider that is one verifies. The realm names the users the user
    /// provider loads, like its service id; tokens stored for another realm or
    /// without one are refused.
    #[expect(
        clippy::too_many_arguments,
        reason = "the arguments of upstream's constructor"
    )]
    pub fn new(
        token_provider: Arc<dyn TokenProviderInterface>,
        user_provider: Arc<dyn UserProviderInterface>,
        request_stack: RequestStack,
        options: RememberMeOptions,
        logger: Option<Arc<dyn LoggerInterface>>,
        token_verifier: Option<Arc<dyn TokenVerifierInterface>>,
        signature_properties: Option<Vec<String>>,
        property_accessor: Option<PropertyAccessorRef>,
        realm: Option<String>,
    ) -> Self {
        let token_verifier = match token_verifier {
            Some(verifier) => Verifier::Own(verifier),
            None if token_provider.as_token_verifier().is_some() => Verifier::Provider,
            None => Verifier::None,
        };
        Self {
            parent: AbstractRememberMeHandler::new(user_provider, request_stack, options, logger),
            token_provider,
            token_verifier,
            signature_properties,
            property_accessor: property_accessor
                .unwrap_or_else(|| Arc::new(PropertyAccess::create_property_accessor())),
            realm,
        }
    }

    /// `getTokenProvider()`.
    pub fn get_token_provider(&self) -> &Arc<dyn TokenProviderInterface> {
        &self.token_provider
    }

    fn token_verifier(&self) -> Option<&dyn TokenVerifierInterface> {
        match &self.token_verifier {
            Verifier::None => None,
            Verifier::Provider => self.token_provider.as_token_verifier(),
            Verifier::Own(verifier) => Some(verifier.as_ref()),
        }
    }

    /// `processRememberMe($rememberMeDetails, $user)`: checks the digest of
    /// the user's properties and renews the token, unless it was renewed
    /// less than a minute ago.
    ///
    /// # Errors
    ///
    /// `AuthenticationException` for a digest that does not match, and
    /// what the property accessor or the token provider throws.
    pub fn process_remember_me(
        &self,
        remember_me_details: &RememberMeDetails,
        user: &UserRef,
    ) -> Result<(), Error> {
        let mut parts = remember_me_details.get_value().splitn(5, ':');
        let last_used = parts.next().unwrap_or_default();
        let series = parts.next().unwrap_or_default();
        let token_digest = parts.next().unwrap_or_default();
        let token_value = parts.next().unwrap_or_default();
        let last_used = DateTimeImmutable::from_timestamp(
            last_used.parse().unwrap_or_default(),
            0,
            php2rs_compatibility_tools::value::datetime::TimeZone::Utc,
        );
        let token = PersistentToken::new(
            remember_me_details.get_user_identifier(),
            series,
            token_value,
            &last_used,
        )?;

        let digest = self.hash_token_signature(user)?;
        let stored_digest = (!token_digest.is_empty()).then_some(token_digest);

        let matches_digest = |stored_digest: &str| {
            digest
                .as_deref()
                .is_some_and(|digest| hash_equals(stored_digest, digest))
        };
        let is_accepted = match (&self.realm, stored_digest) {
            // a token bound to the realm before its user had signature
            // properties is still valid
            (Some(realm), Some(stored_digest)) => {
                matches_digest(stored_digest) || hash_equals(stored_digest, &hash_realm(realm))
            }
            (Some(_), None) => false,
            (None, stored_digest) => stored_digest.is_none_or(matches_digest),
        };
        if !is_accepted {
            return Err(Error::new(
                Class::Authentication,
                "The cookie's hash is invalid.",
            ));
        }

        // if a token was regenerated less than a minute ago, there is no
        // need to regenerate it; if multiple concurrent requests
        // reauthenticate a user we do not want to update the token several
        // times
        if last_used.timestamp() + 60 >= php2rs_compatibility_tools::value::clock::time()
            && (self.realm.is_none() || stored_digest.is_some_and(matches_digest))
        {
            return Ok(());
        }

        let mut token_value = url_safe_base64(&random_bytes(33)?);
        if let Some(digest) = &digest {
            token_value.push(DIGEST_SEPARATOR);
            token_value.push_str(digest);
        }
        let token_last_used = DateTimeImmutable::now(date_default_timezone_get());
        if let Some(verifier) = self.token_verifier() {
            verifier.update_existing_token(&token, &token_value, &token_last_used)?;
        }
        self.token_provider
            .update_token(series, &token_value, &token_last_used)?;

        self.parent.create_cookie(Some(
            &remember_me_details.with_value(&format!("{series}:{token_value}")),
        ))
    }

    /// `hashTokenSignature($this->hashSignatureProperties($user))`.
    fn hash_token_signature(&self, user: &UserRef) -> Result<Option<String>, Error> {
        let properties = self.hash_signature_properties(user)?;
        let Some(realm) = &self.realm else {
            return Ok(properties);
        };

        let realm = hash_realm(realm);
        let Some(properties) = properties else {
            return Ok(Some(realm));
        };

        Ok(Some(short_digest(
            Sha256::new()
                .chain_update(b"realm-properties:")
                .chain_update(realm)
                .chain_update(b":")
                .chain_update(properties),
        )))
    }

    /// `hashSignatureProperties($user)`: the digest of the user's
    /// signature properties (by default its password, when readable), or
    /// `None` when no property is bound.
    fn hash_signature_properties(&self, user: &UserRef) -> Result<Option<String>, Error> {
        let is_default_list = self.signature_properties.is_none();
        let default_list = ["password".to_owned()];
        let properties = self
            .signature_properties
            .as_deref()
            .unwrap_or(&default_list);
        let mut digest = Sha256::new();
        let mut is_bound = false;
        let user_object = user_value(user);

        for property in properties {
            if is_default_list
                && !self
                    .property_accessor
                    .is_readable(&user_object, property.as_str().into())
                    .map_err(|e| property_error(&e))?
            {
                continue;
            }

            let mut value = self
                .property_accessor
                .get_value(&user_object, property.as_str().into())
                .map_err(|e| property_error(&e))?;
            if value.is_null() {
                value = Value::from("");
            }
            let text = match &value {
                Value::Object(object) if object.instance_of("DateTimeInterface") => {
                    date_format_c(object.as_ref())
                        .map(php2rs_compatibility_tools::value::PhpString::from)
                }
                Value::Object(object) if object.is_stringable() => Some(
                    php2rs_compatibility_tools::value::ops::to_string(&value)
                        .map_err(Error::thrown)?,
                ),
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => Some(
                    php2rs_compatibility_tools::value::ops::to_string(&value)
                        .map_err(Error::thrown)?,
                ),
                _ => None,
            };
            let Some(text) = text else {
                return Err(Error::php(
                    "InvalidArgumentException",
                    format!(
                        "The property path \"{property}\" on the user object \"{}\" must return a value that can be cast to a string, but \"{}\" was returned.",
                        user.class(),
                        value.debug_type()
                    ),
                ));
            };

            digest.update(b":");
            digest.update(base64::encode(text.as_bytes()).as_bytes());
            is_bound = true;
        }

        if !is_bound {
            return Ok(None);
        }

        Ok(Some(short_digest(digest)))
    }
}

impl RememberMeHandlerInterface for PersistentRememberMeHandler {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn create_remember_me_cookie(&self, user: &UserRef) -> Result<(), Error> {
        let series = random_bytes(66)?;
        let mut token_value = url_safe_base64(&series[33..]);
        let series = url_safe_base64(&series[..33]);
        if let Some(digest) = self.hash_token_signature(user)? {
            token_value.push(DIGEST_SEPARATOR);
            token_value.push_str(&digest);
        }
        let token: PersistentTokenRef = Arc::new(PersistentToken::new(
            &user.get_user_identifier(),
            &series,
            &token_value,
            &DateTimeImmutable::now(date_default_timezone_get()),
        )?);

        self.token_provider.create_new_token(Arc::clone(&token))?;
        self.parent
            .create_cookie(Some(&RememberMeDetails::from_persistent_token(
                token.as_ref(),
                php2rs_compatibility_tools::value::clock::time() + self.parent.options().lifetime,
            )))
    }

    fn consume_remember_me_cookie(
        &self,
        remember_me_details: &RememberMeDetails,
    ) -> Result<UserRef, Error> {
        let Some((series, token_value)) = remember_me_details.get_value().split_once(':') else {
            return Err(Error::new(
                Class::Authentication,
                "The cookie is incorrectly formatted.",
            ));
        };

        let token = self.token_provider.load_token_by_series(series)?;

        if token.get_user_identifier() != remember_me_details.get_user_identifier() {
            return Err(Error::new(
                Class::Authentication,
                "The cookie's hash is invalid.",
            ));
        }

        // content of $rememberMeDetails is not trustable from here on

        let is_token_valid = match self.token_verifier() {
            Some(verifier) => verifier.verify_token(token.as_ref(), token_value)?,
            None => hash_equals(token.get_token_value(), token_value),
        };
        if !is_token_valid {
            return Err(Error::new(
                Class::CookieTheft,
                "This token was already used. The account is possibly compromised.",
            ));
        }

        let last_used = token.get_last_used().timestamp();
        let expires = last_used + self.parent.options().lifetime;
        if expires < php2rs_compatibility_tools::value::clock::time() {
            return Err(Error::new(Class::Authentication, "The cookie has expired."));
        }

        // Token providers may store a transformed value: the digest is then
        // read from the cookie value that was verified
        let digest = get_digest(token.get_token_value())
            .or_else(|| get_digest(token_value))
            .unwrap_or_default();

        self.parent.consume_remember_me_cookie(
            &RememberMeDetails::new(
                token.get_user_identifier(),
                expires,
                &format!("{last_used}:{series}:{digest}:{}:", token.get_token_value()),
            ),
            |details, user| self.process_remember_me(details, user),
        )
    }

    fn clear_remember_me_cookie(&self) -> Result<(), Error> {
        self.parent.clear_remember_me_cookie()?;

        let Some(request) = self.parent.request_stack().get_main_request() else {
            return Err(Error::php(
                "Error",
                "Call to a member function cookies() on null",
            ));
        };
        let name = Key::from_bytes(self.parent.options().name.as_bytes());
        let cookie = request.with(|r| r.cookies().all().get(&name).cloned());
        let Some(Value::String(cookie)) = cookie else {
            return Ok(());
        };

        let Ok(remember_me_details) = RememberMeDetails::from_raw_cookie(&cookie.to_string_lossy())
        else {
            // malformed cookie should not fail the response and can be
            // simply ignored
            return Ok(());
        };
        let series = remember_me_details
            .get_value()
            .split(':')
            .next()
            .unwrap_or_default();
        self.token_provider.delete_token_by_series(series)
    }
}
