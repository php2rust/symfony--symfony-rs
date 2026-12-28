//! `SealedBoxKmsFactory`.
//!
//! Upstream: symfony/key-management Tests/Local/SealedBoxKmsFactoryTest.php

use php2rs_rustfony_key_management::exception::{INVALID_ARGUMENT, UNSUPPORTED_SCHEME};
use php2rs_rustfony_key_management::factory::KmsFactoryInterface as _;
use php2rs_rustfony_key_management::local::{SealedBoxKms, SealedBoxKmsFactory};
use php2rs_rustfony_key_management::{Dsn, base64_url_safe};
use rstest::rstest;

use super::{keypair, public_key};
use crate::support::{assert_throws, assert_throws_message};

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

fn inline(key: &str) -> Dsn {
    dsn(&format!("sodium-sealed-box://?keys[app]={key}"))
}

fn assert_round_trip(dsn: &Dsn) {
    let kms = SealedBoxKmsFactory.create(dsn).unwrap();
    assert_eq!(SealedBoxKms::CLASS, kms.class());
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(b"hello", &kms.decrypt(&ciphertext, b"").unwrap()[..]);
}

#[rstest]
#[case::memory("sodium-sealed-box://?keys[a]=AAAA")]
#[case::filesystem("sodium-sealed-box+dir:///tmp")]
fn testSupportsBuiltInSchemes(#[case] value: &str) {
    assert!(SealedBoxKmsFactory.supports(&dsn(value)));
}

#[test]
fn testRejectsForeignSchemes() {
    assert!(!SealedBoxKmsFactory.supports(&dsn("sodium://?keys[a]=AAAA")));
}

#[test]
fn testFlysystemSchemeIsNotHandledByThisFactory() {
    assert!(!SealedBoxKmsFactory.supports(&dsn("sodium-sealed-box+fly://service/path")));
}

#[test]
fn testCreateOnUnsupportedSchemeThrows() {
    assert_throws(
        UNSUPPORTED_SCHEME,
        SealedBoxKmsFactory.create(&dsn("sodium://?keys[a]=AAAA")),
    );
}

#[test]
fn testInMemoryDsnRejectsAKeyWhosePlusBecameASpace() {
    let key = php2rs_compatibility_tools::value::base64::encode(&b"\xfb\xef\xbe".repeat(11));
    assert_throws_message(
        INVALID_ARGUMENT,
        "Key \"app\" in the DSN contains whitespace: inline keys must be base64url-encoded or percent-encoded (\"+\" as \"%2B\").",
        SealedBoxKmsFactory.create(&inline(&key)),
    );
}

#[test]
fn testInMemoryDsnRequiresAtLeastOneKey() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "at least one key",
        SealedBoxKmsFactory.create(&dsn("sodium-sealed-box://")),
    );
}

#[test]
fn testFilesystemDsnRequiresPath() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "directory path",
        SealedBoxKmsFactory.create(&dsn("sodium-sealed-box+dir://")),
    );
}

#[test]
fn testInMemoryDsnRoundTripsWithKeypair() {
    assert_round_trip(&inline(&base64_url_safe::encode(&keypair())));
}

#[test]
fn testInMemoryDsnSupportsPublicKeyOnlyEntries() {
    let keypair = keypair();
    let create = |key: &[u8]| {
        SealedBoxKmsFactory
            .create(&inline(&base64_url_safe::encode(key)))
            .unwrap()
    };
    let writer = create(public_key(&keypair));
    let reader = create(&keypair);
    let ciphertext = writer.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(b"hello", &reader.decrypt(&ciphertext, b"").unwrap()[..]);
}
