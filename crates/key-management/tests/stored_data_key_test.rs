//! `StoredDataKey`.
//!
//! Upstream: symfony/key-management Tests/StoredDataKeyTest.php

use php2rs_rustfony_key_management::{Ciphertext, StoredDataKey};
use rstest::rstest;

use crate::support::{hkdf_sha256, hmac_sha256, random};

const REFERENCE: &[u8] = &[0x11; 16];
const OTHER_REFERENCE: &[u8] = &[0x22; 16];
const SECRET: &[u8] = b"secret";
const KEY: &[u8] = &[b'k'; 32];
const EMAIL: &[u8] = b"user.email";

/// `StoredDataKey::bindingFor()`.
fn binding(reference: &[u8], scope: &[u8], key: &[u8], secret: &[u8]) -> Vec<u8> {
    let binding = StoredDataKey::binding_for(reference, scope, key, secret);
    binding.as_bytes().to_vec()
}

/// `StoredDataKey::wrappingContextFor()`.
fn context(reference: &[u8], scope: &[u8]) -> Vec<u8> {
    let context = StoredDataKey::wrapping_context_for(reference, scope);
    context.as_bytes().to_vec()
}

/// `pack('n', 16).self::REFERENCE.'user.email'`.
fn pair() -> Vec<u8> {
    [b"\0\x10", REFERENCE, EMAIL].concat()
}

#[test]
fn testARowStatesTheBindingItWasMintedUnder() {
    let binding = binding(REFERENCE, EMAIL, KEY, SECRET);
    let wrapped = Ciphertext::new("wrapped", "app");
    let row = StoredDataKey::new(REFERENCE, EMAIL, wrapped, "aws", binding.clone());
    assert_eq!(binding, row.binding.as_bytes());
}

#[test]
fn testTwoScopesAreBoundDifferentlyUnderOneKey() {
    assert_ne!(
        binding(REFERENCE, b"tenant-a.user", KEY, SECRET),
        binding(REFERENCE, b"tenant-b.user", KEY, SECRET)
    );
}

#[test]
fn testTwoKeysBindOneScopeDifferently() {
    assert_ne!(
        binding(REFERENCE, EMAIL, &[b'a'; 32], SECRET),
        binding(REFERENCE, EMAIL, &[b'b'; 32], SECRET)
    );
}

#[test]
fn testTwoSecretsBindOneKeyDifferently() {
    assert_ne!(
        binding(REFERENCE, EMAIL, KEY, b"a"),
        binding(REFERENCE, EMAIL, KEY, b"b")
    );
}

#[test]
fn testTwoReferencesAreBoundDifferentlyUnderOneKeyAndScope() {
    assert_ne!(
        binding(REFERENCE, EMAIL, KEY, SECRET),
        binding(OTHER_REFERENCE, EMAIL, KEY, SECRET)
    );
}

#[test]
fn testAReferenceDoesNotRunIntoTheScopeItIsBoundWith() {
    assert_ne!(
        binding(b"ab", b"cd", KEY, SECRET),
        binding(b"abc", b"d", KEY, SECRET)
    );
}

#[test]
fn testABindingIsAlwaysTheSameWidth() {
    assert_eq!(32, binding(b"", b"", KEY, SECRET).len());
    assert_eq!(32, binding(REFERENCE, &[b's'; 191], KEY, SECRET).len());
}

#[test]
fn testABindingDoesNotCarryTheKeyItIsDerivedFrom() {
    let key = random(32);
    let binding = binding(REFERENCE, EMAIL, &key, SECRET);
    assert_ne!(key, binding);
    assert_ne!(hmac_sha256(&pair(), &key), binding);
}

/// Each stored data key has this derivation: a change makes all of them
/// unreadable.
#[test]
fn testTheDerivationIsNamespacedAndVersioned() {
    let salt = hkdf_sha256(
        SECRET,
        b"symfony/key-management/data-key-binding-salt/v1",
        b"",
    );
    let key = hkdf_sha256(KEY, b"symfony/key-management/data-key-binding/v2", &salt);
    assert_eq!(
        hmac_sha256(&pair(), &key),
        binding(REFERENCE, EMAIL, KEY, SECRET)
    );
}

/// The rows that 8.2.0 wrote have this binding until they are moved.
#[test]
fn testTheV1DerivationIsTheOne820Stored() {
    let key = hkdf_sha256(KEY, b"symfony/key-management/data-key-binding/v1", SECRET);
    let v1 = StoredDataKey::v1_binding_for(REFERENCE, EMAIL, KEY, SECRET);
    assert_eq!(hmac_sha256(&pair(), &key), v1.as_bytes());
    assert_ne!(binding(REFERENCE, EMAIL, KEY, SECRET), v1.as_bytes());
}

/// The secret of a store is often the secret of the application, which
/// other features use as the key of their HMACs.
#[rstest]
#[case::v1_key_of_32_bytes(32, "symfony/key-management/data-key-binding/v1")]
#[case::v2_key_of_32_bytes(32, "symfony/key-management/data-key-binding/v2")]
#[case::v1_key_of_56_bytes(56, "symfony/key-management/data-key-binding/v1")]
#[case::v2_key_of_56_bytes(56, "symfony/key-management/data-key-binding/v2")]
fn testTheBindingIsNotDerivedFromAnHmacOfTheKeyUnderTheSecret(
    #[case] key_bytes: usize,
    #[case] info: &str,
) {
    let key = vec![b'k'; key_bytes];
    let derived = hmac_sha256(
        &[info.as_bytes(), b"\x01"].concat(),
        &hmac_sha256(&key, SECRET),
    );
    assert_ne!(
        hmac_sha256(&pair(), &derived),
        binding(REFERENCE, EMAIL, &key, SECRET)
    );
}

#[test]
fn testTwoScopesGetTheirOwnWrappingContext() {
    assert_ne!(
        context(REFERENCE, b"tenant-a.user"),
        context(REFERENCE, b"tenant-b.user")
    );
}

#[test]
fn testTwoReferencesGetTheirOwnWrappingContext() {
    assert_ne!(context(REFERENCE, EMAIL), context(OTHER_REFERENCE, EMAIL));
}

#[test]
fn testAReferenceDoesNotRunIntoTheScopeItIsWrappedWith() {
    assert_ne!(context(b"ab", b"cd"), context(b"abc", b"d"));
}

#[test]
fn testTheWrappingContextIsRebuiltFromWhatTheRowStates() {
    assert_eq!(context(REFERENCE, EMAIL), context(REFERENCE, EMAIL));
}

#[test]
fn testTheWrappingContextIsNamespacedAndVersioned() {
    let label = &b"symfony/key-management/data-key-wrapping/v1"[..];
    assert_eq!([label, &pair()].concat(), context(REFERENCE, EMAIL));
}

#[test]
fn testTheWrappingContextIsNotTheBinding() {
    assert_ne!(
        binding(REFERENCE, EMAIL, KEY, SECRET),
        context(REFERENCE, EMAIL)
    );
}
