//! The key that each stored payload derives from the stored data key.
//!
//! Upstream: symfony/key-management Tests/StoredPayloadKeyTest.php

use std::sync::Arc;

use aes_gcm::aead::{Aead as _, KeyInit as _, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_rustfony_key_management::exception::{DECRYPTION_FAILED, INVALID_ARGUMENT};
use php2rs_rustfony_key_management::{
    Envelope, EnvelopeDecrypterInterface as _, EnvelopeEncrypterInterface as _,
    RewrappableDataKeyStoreInterface as _, StoredEnvelopeEncrypter,
};
use rstest::rstest;

use crate::fixtures::{FixedKeyStore, default_store};
use crate::support::{assert_throws, assert_throws_message, hex, hkdf_sha256};

const ROOT_KEY: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const FIRST_FRAME: &str = "0200097265666572656e6365202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f000102030405060708090a0b894570b2b4abf51b8801ef6884df42b9eaa2451a78673e026ede6c";
const SECOND_FRAME: &str = "0200097265666572656e6365404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f000102030405060708090a0b9bd54e1e8a2f2f3977496e2d515b5ba6bae34848416ce26fd3bc2a";

fn encrypter() -> StoredEnvelopeEncrypter {
    let store = FixedKeyStore {
        reference: "reference",
        key: hex(ROOT_KEY),
    };
    StoredEnvelopeEncrypter::new(Arc::new(store), None)
}

fn frame_of(envelope: &Envelope) -> String {
    String::from_utf8(bin2hex(envelope.to_bytes().as_bytes())).unwrap()
}

#[rstest]
#[case::first_salt(FIRST_FRAME)]
#[case::second_salt(SECOND_FRAME)]
fn testDecryptsIndependentVectorsWithTheSameIvAndDifferentSalts(#[case] frame: &str) {
    let envelope = Envelope::from_bytes(&hex(frame)).unwrap();
    let plaintext = encrypter().decrypt(&envelope, b"context").unwrap();
    assert_eq!(b"hello\0world", &plaintext[..]);
    assert_eq!(hex("000102030405060708090a0b"), envelope.iv.as_bytes());
    assert_eq!(frame, frame_of(&envelope));
}

#[test]
fn testTheStoredFrameCarriesItsSaltBeforeTheIv() {
    let envelope = Envelope::referencing(
        "reference",
        hex("000102030405060708090a0b"),
        hex("894570b2b4abf51b8801ef6884df42b9"),
        hex("eaa2451a78673e026ede6c"),
        hex("202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f"),
    )
    .unwrap();
    assert_eq!(FIRST_FRAME, frame_of(&envelope));
}

/// `openssl_decrypt(…, 'aes-256-gcm', $key, …)`.
fn open(envelope: &Envelope, key: &[u8], aad: &[u8]) -> Option<Vec<u8>> {
    let nonce: [u8; 12] = envelope.iv.as_bytes().try_into().unwrap();
    let msg = [envelope.ciphertext.as_bytes(), envelope.tag.as_bytes()].concat();
    Aes256Gcm::new_from_slice(key)
        .unwrap()
        .decrypt(&Nonce::from(nonce), Payload { msg: &msg, aad })
        .ok()
}

#[rstest]
#[case::empty(b"")]
#[case::text(b"hello\0world")]
#[case::binary(b"\0\xFF\x80")]
fn testEncryptUsesADerivedKeyAndAuthenticatesTheSalt(#[case] plaintext: &[u8]) {
    let encrypter = encrypter();
    let envelope = encrypter.encrypt(b"scope", plaintext, b"context").unwrap();
    let bytes = envelope.to_bytes();
    let bytes = bytes.as_bytes();
    assert_eq!(1 + 2 + 9 + 32 + 12 + 16 + plaintext.len(), bytes.len());
    let salt = &bytes[12..44];
    assert_eq!(salt, envelope.salt.as_bytes());

    let root = hex(ROOT_KEY);
    let info = b"symfony/key-management/stored-envelope/v1";
    let aad = [&b"\x02\0\x09reference\0\x20"[..], salt, b"context"].concat();
    let derived = hkdf_sha256(&root, info, salt);
    assert_eq!(Some(plaintext.to_vec()), open(&envelope, &derived, &aad));
    assert_eq!(None, open(&envelope, &root, &aad));

    let reparsed = Envelope::from_bytes(bytes).unwrap();
    assert_eq!(
        plaintext,
        &encrypter.decrypt(&reparsed, b"context").unwrap()[..]
    );
}

#[test]
fn testEachPayloadGetsItsOwnSaltWhileSharingTheStoredKey() {
    let store = Arc::new(default_store());
    let encrypter = StoredEnvelopeEncrypter::new(store.clone(), None);
    let encrypt = || encrypter.encrypt(b"scope", b"hello", b"").unwrap();
    let (first, second) = (encrypt(), encrypt());
    assert_eq!(32, first.salt.len());
    assert_eq!(32, second.salt.len());
    assert_ne!(first.salt, second.salt);
    assert_eq!(first.reference, second.reference);
    assert_eq!(1, store.all(None).unwrap().len());
    assert_eq!(b"hello", &encrypter.decrypt(&first, b"").unwrap()[..]);
    assert_eq!(b"hello", &encrypter.decrypt(&second, b"").unwrap()[..]);
}

#[rstest]
#[case::empty(0)]
#[case::short(31)]
#[case::long(33)]
fn testSaltOfTheWrongLengthIsRejected(#[case] length: usize) {
    assert_throws_message(
        INVALID_ARGUMENT,
        "Envelope \"salt\" must be 32 bytes long",
        Envelope::referencing(
            "reference",
            vec![b'I'; 12],
            vec![b'T'; 16],
            "ciphertext",
            vec![b'S'; length],
        ),
    );
}

#[rstest]
#[case::salt(43)]
#[case::iv(55)]
#[case::tag(71)]
fn testTruncatedSaltIvAndTagAreRejected(#[case] length: usize) {
    assert_throws(
        INVALID_ARGUMENT,
        Envelope::from_bytes(&hex(FIRST_FRAME)[..length]),
    );
}

#[test]
fn testTamperingWithTheSaltIsRejected() {
    let mut bytes = hex(FIRST_FRAME);
    bytes[12] ^= 1;
    let envelope = Envelope::from_bytes(&bytes).unwrap();
    assert_throws(
        DECRYPTION_FAILED,
        encrypter().decrypt(&envelope, b"context"),
    );
}
