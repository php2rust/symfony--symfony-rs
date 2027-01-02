//! Port of Symfony\Component\Security\Core\Signature\SignatureHasher.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Signature/SignatureHasher.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use sha2::{Digest, Sha256};
use symfony_clock::PsrClockInterface;
use symfony_property_access::PropertyAccessorInterface;

use super::ExpiredSignatureStorage;
use crate::exception::{Class, Error};
use crate::user::UserRef;
use crate::user::user_interface::user_value;
use crate::util::{hash_equals, hmac_sha256};

/// The property accessor the hasher reads the user's properties with.
pub type PropertyAccessorRef = Arc<dyn PropertyAccessorInterface + Send + Sync>;

/// `class SignatureHasher`: creates and validates the secure hashes of
/// login links and remember-me cookies.
pub struct SignatureHasher {
    property_accessor: PropertyAccessorRef,
    signature_properties: Vec<String>,
    secrets: Vec<Vec<u8>>,
    expired_signatures_storage: Option<ExpiredSignatureStorage>,
    max_uses: Option<i64>,
    clock: Option<Arc<dyn PsrClockInterface>>,
}

/// `#[\SensitiveParameter]`: the secret is not shown.
impl std::fmt::Debug for SignatureHasher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignatureHasher")
            .field("signature_properties", &self.signature_properties)
            .field(
                "expired_signatures_storage",
                &self.expired_signatures_storage,
            )
            .field("max_uses", &self.max_uses)
            .finish_non_exhaustive()
    }
}

impl SignatureHasher {
    /// `new SignatureHasher($propertyAccessor, $signatureProperties,
    /// $secret, $expiredSignaturesStorage, $maxUses)`: the hash is
    /// invalidated when one of the user's `$signatureProperties` changes;
    /// with a storage, `$maxUses` limits how often a hash is accepted.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty secret.
    pub fn new(
        property_accessor: PropertyAccessorRef,
        signature_properties: Vec<String>,
        secret: &[u8],
        expired_signatures_storage: Option<ExpiredSignatureStorage>,
        max_uses: Option<i64>,
    ) -> Result<Self, Error> {
        Self::with_secrets(
            property_accessor,
            signature_properties,
            &[secret],
            expired_signatures_storage,
            max_uses,
        )
    }

    /// `new SignatureHasher(...)` with a list of secrets, to rotate them:
    /// the first one signs, all of them verify.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for no secret or an empty one.
    pub fn with_secrets(
        property_accessor: PropertyAccessorRef,
        signature_properties: Vec<String>,
        secrets: &[&[u8]],
        expired_signatures_storage: Option<ExpiredSignatureStorage>,
        max_uses: Option<i64>,
    ) -> Result<Self, Error> {
        if secrets.is_empty() || secrets.iter().any(|secret| secret.is_empty()) {
            return Err(Error::new(
                Class::InvalidArgument,
                "A non-empty secret is required.",
            ));
        }

        Ok(Self {
            property_accessor,
            signature_properties,
            secrets: secrets.iter().map(|secret| secret.to_vec()).collect(),
            expired_signatures_storage,
            max_uses,
            clock: None,
        })
    }

    /// `$clock`: the clock that says whether a signature has expired.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn PsrClockInterface>) -> Self {
        self.clock = Some(clock);
        self
    }

    /// `$this->clock?->now()->getTimestamp() ?? time()`.
    fn now(&self) -> i64 {
        self.clock
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            })
    }

    /// `$purpose`: what the hashes are used for, such as `login_link`;
    /// hashes made for another purpose are rejected. An empty purpose
    /// changes nothing.
    #[must_use]
    pub fn for_purpose(mut self, purpose: &str) -> Self {
        if !purpose.is_empty() {
            for secret in &mut self.secrets {
                *secret = hmac_sha256(purpose.as_bytes(), secret);
            }
        }
        self
    }

    /// `acceptSignatureHash($userIdentifier, $expires, $hash)`: verifies
    /// the hash with the user identifier and expire time, before the user
    /// is loaded from a provider.
    ///
    /// # Errors
    ///
    /// `ExpiredSignatureException` when `$expires` is past,
    /// `InvalidSignatureException` when the hash does not match.
    pub fn accept_signature_hash(
        &self,
        user_identifier: &str,
        expires: i64,
        hash: &str,
    ) -> Result<(), Error> {
        self.accept_signature_hash_with(user_identifier, expires, hash, &PhpArray::new())
    }

    /// `acceptSignatureHash($userIdentifier, $expires, $hash,
    /// $parameters)`, with extra values that the signature covers.
    ///
    /// # Errors
    ///
    /// Those of [`SignatureHasher::accept_signature_hash`], and
    /// `\InvalidArgumentException` for a parameter that is no scalar and
    /// not stringable.
    pub fn accept_signature_hash_with(
        &self,
        user_identifier: &str,
        expires: i64,
        hash: &str,
        parameters: &PhpArray,
    ) -> Result<(), Error> {
        if expires < self.now() {
            return Err(expired("Signature has expired."));
        }
        if !self.has_valid_hmac(hash, expires, user_identifier, parameters)? {
            return Err(invalid());
        }
        Ok(())
    }

    /// `verifySignatureHash($user, $expires, $hash)`.
    ///
    /// # Errors
    ///
    /// `ExpiredSignatureException` when `$expires` is past or the hash
    /// was used `$maxUses` times, `InvalidSignatureException` when it does
    /// not match, and what reading the user's properties throws.
    pub fn verify_signature_hash(
        &self,
        user: &UserRef,
        expires: i64,
        hash: &str,
    ) -> Result<(), Error> {
        self.verify_signature_hash_with(user, expires, hash, &PhpArray::new())
    }

    /// `verifySignatureHash($user, $expires, $hash, $parameters)`, with
    /// extra values that the signature covers.
    ///
    /// # Errors
    ///
    /// Those of [`SignatureHasher::verify_signature_hash`], and
    /// `\InvalidArgumentException` for a parameter that is no scalar and
    /// not stringable.
    pub fn verify_signature_hash_with(
        &self,
        user: &UserRef,
        expires: i64,
        hash: &str,
        parameters: &PhpArray,
    ) -> Result<(), Error> {
        let now = self.now();
        if expires < now {
            return Err(expired("Signature has expired."));
        }

        let fields = self.fields(user, parameters)?;
        let fields_hash = split_hash(hash).1;
        // hashes made before the second half was keyed with the secret stay
        // valid until they expire
        if !self
            .secrets
            .iter()
            .map(|secret| Some(secret.as_slice()))
            .chain([None])
            .any(|secret| hash_equals(hash_fields(&fields, secret).as_bytes(), fields_hash))
            || !self.has_valid_hmac(hash, expires, &user.get_user_identifier(), parameters)?
        {
            return Err(invalid());
        }

        // the usages are counted until the signature expires, including the
        // second of its expiry time
        if let (Some(storage), Some(max_uses)) = (&self.expired_signatures_storage, self.max_uses)
            && max_uses != 0
            && storage.increment_usages(hash, Some(expires - now + 1))? > max_uses
        {
            return Err(expired(&format!(
                "Signature can only be used \"{max_uses}\" times."
            )));
        }
        Ok(())
    }

    /// `computeSignatureHash($user, $expires)`: the secure hash for the
    /// user and expire time.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when a property is not a value that can
    /// be cast to a string, and what reading it throws.
    pub fn compute_signature_hash(&self, user: &UserRef, expires: i64) -> Result<String, Error> {
        self.compute_signature_hash_with(user, expires, &PhpArray::new())
    }

    /// `computeSignatureHash($user, $expires, $parameters)`, with extra
    /// values that the signature covers.
    ///
    /// # Errors
    ///
    /// Those of [`SignatureHasher::compute_signature_hash`], and
    /// `\InvalidArgumentException` for a parameter that is no scalar and
    /// not stringable.
    pub fn compute_signature_hash_with(
        &self,
        user: &UserRef,
        expires: i64,
        parameters: &PhpArray,
    ) -> Result<String, Error> {
        let secret = self.secrets.first().map_or(&[][..], Vec::as_slice);
        let fields_hash = hash_fields(&self.fields(user, parameters)?, Some(secret));
        let mut payload = fields_hash.clone().into_bytes();
        payload.extend(squash_parameters(parameters)?);
        payload.extend(format!(":{expires}:{}", user.get_user_identifier()).bytes());

        Ok(generate_hash(secret, &payload) + &fields_hash)
    }

    /// The `$fields` of `computeFieldsHash($user, $parameters, $secret)`:
    /// the signature properties and the extra parameters, which
    /// [`hash_fields`] hashes.
    fn fields(&self, user: &UserRef, parameters: &PhpArray) -> Result<Vec<u8>, Error> {
        let mut fields = Vec::new();
        let user_value = user_value(user);

        for property in &self.signature_properties {
            let value = self
                .property_accessor
                .get_value(&user_value, property.as_str().into())
                .map_err(|e| Error::thrown(e.to_thrown()))?;
            fields.push(b':');
            fields.extend(field_value(value, property, user)?);
        }
        fields.extend(squash_parameters(parameters)?);

        Ok(fields)
    }

    /// `hasValidHmac($hash, $expires, $userIdentifier, $parameters)`.
    fn has_valid_hmac(
        &self,
        hash: &str,
        expires: i64,
        user_identifier: &str,
        parameters: &PhpArray,
    ) -> Result<bool, Error> {
        // the expiry time and the identifier must not be able to move into
        // the second half of the hash
        if hash.len() != 88 {
            return Ok(false);
        }

        let (hmac, fields_hash) = split_hash(hash);
        // the parameters come before the identifier, so that no identifier
        // can be read as parameters
        let mut payload = fields_hash.to_vec();
        payload.extend(squash_parameters(parameters)?);
        payload.extend(format!(":{expires}:{user_identifier}").bytes());

        Ok(self
            .secrets
            .iter()
            .any(|secret| hash_equals(generate_hash(secret, &payload).as_bytes(), hmac)))
    }
}

/// The hash of `computeFieldsHash($user, $parameters, $secret)`: the second
/// half of the hash. Without a secret it is the unkeyed hash of older
/// versions.
fn hash_fields(fields: &[u8], secret: Option<&[u8]>) -> String {
    match secret {
        Some(secret) => url_safe_base64(&hmac_sha256(fields, secret)),
        None => url_safe_base64(&Sha256::digest(fields)),
    }
}

/// `substr($hash, 0, 44)` and `substr($hash, 44)`.
fn split_hash(hash: &str) -> (&[u8], &[u8]) {
    let hash = hash.as_bytes();
    hash.split_at(hash.len().min(44))
}

/// `squashParameters($parameters)`: the extra parameters as a single string
/// that can take part in the signature.
fn squash_parameters(parameters: &PhpArray) -> Result<Vec<u8>, Error> {
    let mut parameters = parameters.clone();
    parameters.ksort();

    let mut result = Vec::new();
    for (key, value) in parameters.iter() {
        let key = match key {
            Key::Int(index) => index.to_string().into_bytes(),
            Key::Str(name) => name.as_bytes().to_vec(),
        };
        let text = match value {
            // booleans travel in the query string as "0" and "1", sign them
            // the same way
            Value::Bool(value) => if *value { "1" } else { "0" }.into(),
            Value::Int(_) | Value::Float(_) | Value::String(_) => {
                php2rs_compatibility_tools::value::ops::to_string(value).map_err(Error::thrown)?
            }
            Value::Object(object) if object.is_stringable() => {
                php2rs_compatibility_tools::value::ops::to_string(value).map_err(Error::thrown)?
            }
            _ => {
                return Err(Error::php(
                    "InvalidArgumentException",
                    format!(
                        "Login link parameter \"{}\" must be a scalar or a stringable object, \"{}\" given.",
                        String::from_utf8_lossy(&key),
                        value.debug_type()
                    ),
                ));
            }
        };
        result.push(b':');
        result.extend(php2rs_compatibility_tools::value::base64::encode(&key).bytes());
        result.push(b'_');
        result.extend(php2rs_compatibility_tools::value::base64::encode(text.as_bytes()).bytes());
    }
    Ok(result)
}

/// `generateHash($secret, $tokenValue)`.
fn generate_hash(secret: &[u8], token_value: &[u8]) -> String {
    url_safe_base64(&hmac_sha256(token_value, secret))
}

/// What one property adds to the fields hash: `serialize()` of an enum
/// case, else `base64_encode()` of the value as a string (`format('c')` of
/// a date, `''` for `null`).
fn field_value(value: Value, property: &str, user: &UserRef) -> Result<Vec<u8>, Error> {
    let value = if value.is_null() {
        Value::from("")
    } else {
        value
    };
    if let Value::Object(object) = &value
        && object.instance_of("UnitEnum")
    {
        return Ok(
            php2rs_compatibility_tools::value::serialize::serialize(&value)
                .as_bytes()
                .to_vec(),
        );
    }
    let text = match &value {
        Value::Object(object) if object.instance_of("DateTimeInterface") => {
            date_format_c(object.as_ref())
                .ok_or_else(|| not_stringable(property, user, &value))?
                .into_bytes()
        }
        Value::Object(object) if object.is_stringable() => {
            php2rs_compatibility_tools::value::ops::to_string(&value)
                .map_err(Error::thrown)?
                .as_bytes()
                .to_vec()
        }
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            php2rs_compatibility_tools::value::ops::to_string(&value)
                .map_err(Error::thrown)?
                .as_bytes()
                .to_vec()
        }
        _ => return Err(not_stringable(property, user, &value)),
    };
    Ok(php2rs_compatibility_tools::value::base64::encode(&text).into_bytes())
}

/// `$value->format('c')` of a `DateTimeImmutable` or `DateTime`.
fn date_format_c(object: &dyn PhpObject) -> Option<String> {
    use php2rs_compatibility_tools::value::datetime::{DateTime, DateTimeImmutable};
    if let Some(date) = object.downcast_ref::<DateTimeImmutable>() {
        return Some(date.format("c"));
    }
    object
        .downcast_ref::<DateTime>()
        .map(|date| date.format("c"))
}

fn not_stringable(property: &str, user: &UserRef, value: &Value) -> Error {
    Error::php(
        "InvalidArgumentException",
        format!(
            "The property path \"{property}\" on the user object \"{}\" must return a value that can be cast to a string, but \"{}\" was returned.",
            user.class(),
            value.debug_type()
        ),
    )
}

/// `strtr(base64_encode($bytes), '+/=', '-_~')`.
fn url_safe_base64(bytes: &[u8]) -> String {
    php2rs_compatibility_tools::value::base64::encode(bytes)
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            '=' => '~',
            c => c,
        })
        .collect()
}

fn expired(message: &str) -> Error {
    Error::new(Class::ExpiredSignature, message)
}

fn invalid() -> Error {
    Error::new(Class::InvalidSignature, "Invalid or expired signature.")
}
