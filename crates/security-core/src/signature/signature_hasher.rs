//! Port of Symfony\Component\Security\Core\Signature\SignatureHasher.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Signature/SignatureHasher.php

use std::sync::Arc;

use php_value::{PhpObject, Value};
use sha2::{Digest, Sha256};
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
    secret: Vec<u8>,
    expired_signatures_storage: Option<ExpiredSignatureStorage>,
    max_uses: Option<i64>,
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
    /// `InvalidArgumentException` for an empty secret (or `'0'`).
    pub fn new(
        property_accessor: PropertyAccessorRef,
        signature_properties: Vec<String>,
        secret: &[u8],
        expired_signatures_storage: Option<ExpiredSignatureStorage>,
        max_uses: Option<i64>,
    ) -> Result<Self, Error> {
        if secret.is_empty() || secret == b"0" {
            return Err(Error::new(
                Class::InvalidArgument,
                "A non-empty secret is required.",
            ));
        }

        Ok(Self {
            property_accessor,
            signature_properties,
            secret: secret.to_vec(),
            expired_signatures_storage,
            max_uses,
        })
    }

    /// `$purpose`: what the hashes are used for, such as `login_link`;
    /// hashes made for another purpose are rejected. An empty purpose
    /// changes nothing.
    #[must_use]
    pub fn for_purpose(mut self, purpose: &str) -> Self {
        if !purpose.is_empty() {
            self.secret = hmac_sha256(purpose.as_bytes(), &self.secret);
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
        if expires < php_value::clock::time() {
            return Err(expired("Signature has expired."));
        }
        let hash = hash.as_bytes();
        let split = hash.len().min(44);
        let (hmac, fields_hash) = hash.split_at(split);
        let mut payload = fields_hash.to_vec();
        payload.extend(format!(":{expires}:{user_identifier}").bytes());

        if !hash_equals(hmac, self.generate_hash(&payload).as_bytes()) {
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
        let now = php_value::clock::time();
        if expires < now {
            return Err(expired("Signature has expired."));
        }

        if !hash_equals(
            hash.as_bytes(),
            self.compute_signature_hash(user, expires)?.as_bytes(),
        ) {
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
        let user_identifier = user.get_user_identifier();
        let mut fields_hash = Sha256::new();
        let user_value = user_value(user);

        for property in &self.signature_properties {
            let value = self
                .property_accessor
                .get_value(&user_value, property.as_str().into())
                .map_err(|e| Error::thrown(e.to_thrown()))?;
            let value = field_value(value, property, user)?;
            fields_hash.update(b":");
            fields_hash.update(&value);
        }

        let fields_hash = url_safe_base64(&fields_hash.finalize());

        let mut payload = fields_hash.as_bytes().to_vec();
        payload.extend(format!(":{expires}:{user_identifier}").bytes());
        Ok(self.generate_hash(&payload) + &fields_hash)
    }

    fn generate_hash(&self, token_value: &[u8]) -> String {
        url_safe_base64(&hmac_sha256(token_value, &self.secret))
    }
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
        return Ok(php_value::serialize::serialize(&value).as_bytes().to_vec());
    }
    let text = match &value {
        Value::Object(object) if object.instance_of("DateTimeInterface") => {
            date_format_c(object.as_ref())
                .ok_or_else(|| not_stringable(property, user, &value))?
                .into_bytes()
        }
        Value::Object(object) if object.is_stringable() => php_value::ops::to_string(&value)
            .map_err(Error::thrown)?
            .as_bytes()
            .to_vec(),
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            php_value::ops::to_string(&value)
                .map_err(Error::thrown)?
                .as_bytes()
                .to_vec()
        }
        _ => return Err(not_stringable(property, user, &value)),
    };
    Ok(php_value::base64::encode(&text).into_bytes())
}

/// `$value->format('c')` of a `DateTimeImmutable` or `DateTime`.
fn date_format_c(object: &dyn PhpObject) -> Option<String> {
    use php_value::datetime::{DateTime, DateTimeImmutable};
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
    php_value::base64::encode(bytes)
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
