//! Port of Symfony\Component\KeyManagement\StoredDataKey.php: a data key
//! as a store keeps it, wrapped.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management StoredDataKey.php

use php2rs_compatibility_tools::value::PhpString;

use crate::ciphertext::Ciphertext;
use crate::crypto::{hkdf_sha256, hmac_sha256};

const BINDING_INFO: &[u8] = b"symfony/key-management/data-key-binding/v2";
const BINDING_SALT_INFO: &[u8] = b"symfony/key-management/data-key-binding-salt/v1";
const V1_BINDING_INFO: &[u8] = b"symfony/key-management/data-key-binding/v1";
const WRAPPING_LABEL: &[u8] = b"symfony/key-management/data-key-wrapping/v1";

/// `final class StoredDataKey`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDataKey {
    pub reference: PhpString,
    pub scope: PhpString,
    pub wrapped: Ciphertext,
    /// The name of the KMS client that wrapped the key.
    pub client: PhpString,
    /// What ties the key to its reference and scope, see
    /// [`StoredDataKey::binding_for`].
    pub binding: PhpString,
}

/// `pack('n', strlen($reference)).$reference.$scope`: the length keeps two
/// different pairs from giving the same bytes.
fn pair(reference: &[u8], scope: &[u8]) -> Vec<u8> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "pack('n', strlen($reference))"
    )]
    let length = (reference.len() as u16).to_be_bytes();
    [&length, reference, scope].concat()
}

impl StoredDataKey {
    /// `StoredDataKey::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\StoredDataKey";

    /// `new StoredDataKey($reference, $scope, $wrapped, $client,
    /// $binding)`.
    pub fn new(
        reference: impl Into<PhpString>,
        scope: impl Into<PhpString>,
        wrapped: Ciphertext,
        client: impl Into<PhpString>,
        binding: impl Into<PhpString>,
    ) -> Self {
        Self {
            reference: reference.into(),
            scope: scope.into(),
            wrapped,
            client: client.into(),
            binding: binding.into(),
        }
    }

    /// `StoredDataKey::bindingFor($reference, $scope, $plaintext,
    /// $secret)`: the proof that a store that knows `secret` made the data
    /// key for this reference and scope. Without it, who writes to the
    /// database could give a key of one scope to another one.
    pub fn binding_for(
        reference: &[u8],
        scope: &[u8],
        plaintext: &[u8],
        secret: &[u8],
    ) -> PhpString {
        let salt = hkdf_sha256(secret, BINDING_SALT_INFO, b"");
        let key = hkdf_sha256(plaintext, BINDING_INFO, &salt);
        PhpString::from(hmac_sha256(&pair(reference, scope), &key).to_vec())
    }

    /// `StoredDataKey::v1BindingFor(…)`: the binding of Symfony 8.2.0,
    /// which has the secret itself as the salt. Only a rewrap that is asked
    /// to accepts it.
    pub fn v1_binding_for(
        reference: &[u8],
        scope: &[u8],
        plaintext: &[u8],
        secret: &[u8],
    ) -> PhpString {
        let key = hkdf_sha256(plaintext, V1_BINDING_INFO, secret);
        PhpString::from(hmac_sha256(&pair(reference, scope), &key).to_vec())
    }

    /// Whether `$row->binding` is the one that a secret of `secrets` gives
    /// for `plaintext`: what the stores of PHP check with `hash_equals()`.
    pub fn is_bound(
        &self,
        plaintext: &[u8],
        secrets: &[PhpString],
        accept_v1_binding: bool,
    ) -> bool {
        let matches = |binding: PhpString| {
            crate::crypto::hash_equals(self.binding.as_bytes(), binding.as_bytes())
        };
        let (reference, scope) = (self.reference.as_bytes(), self.scope.as_bytes());
        secrets.iter().map(PhpString::as_bytes).any(|secret| {
            matches(Self::binding_for(reference, scope, plaintext, secret))
                || (accept_v1_binding
                    && matches(Self::v1_binding_for(reference, scope, plaintext, secret)))
        })
    }

    /// `StoredDataKey::wrappingContextFor($reference, $scope)`: the
    /// associated data for the wrapping, where the backend binds one.
    pub fn wrapping_context_for(reference: &[u8], scope: &[u8]) -> PhpString {
        PhpString::from([WRAPPING_LABEL, &pair(reference, scope)].concat())
    }
}
