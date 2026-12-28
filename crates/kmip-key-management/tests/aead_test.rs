//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\AeadTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/AeadTest.php

use std::sync::{Arc, Mutex};

use php2rs_rustfony_kmip_key_management::kmip::aead::DEFAULT_IV_LENGTH;
use php2rs_rustfony_kmip_key_management::kmip::request_client_interface::{
    AAD, BLOCK_CIPHER_MODE, CRYPTOGRAPHIC_ALGORITHM, CRYPTOGRAPHIC_PARAMETERS, DATA, DECRYPT,
    ENCRYPT, IV, IV_LENGTH, TAG, TAG_LENGTH, UNIQUE_IDENTIFIER,
};
use php2rs_rustfony_kmip_key_management::kmip::{
    Aead, Fields, Item, ProtocolVersion, RequestClientInterface, ttlv,
};
use rstest::rstest;
use symfony_key_management::Ciphertext;
use symfony_key_management::exception::{DECRYPTION_FAILED, INVALID_ARGUMENT, RUNTIME, Result};

use crate::support::{assert_throws, assert_throws_message, bytes, client, key, tag};

const HEADER_LENGTH: usize = 10;
const TAG_LENGTH_BYTES: usize = 16;
/// The format, AES and GCM.
const HEADER: &[u8] = b"\x01\0\0\0\x03\0\0\0\x09";

fn aead(iv_length: i64) -> Result<Aead> {
    Aead::new(iv_length, b"aes-gcm", None)
}

fn default_aead() -> Aead {
    aead(DEFAULT_IV_LENGTH).unwrap()
}

fn ciphertext(encrypted: &str) -> Ciphertext {
    let blob = [
        HEADER,
        b"\x0C",
        &[b'i'; 12],
        &[b't'; TAG_LENGTH_BYTES],
        encrypted.as_bytes(),
    ];
    Ciphertext::new(blob.concat(), "key")
}

type Requests = Arc<Mutex<Vec<(i64, Fields)>>>;

/// A client that keeps the requests.
fn recording_client() -> (Arc<dyn RequestClientInterface>, Requests) {
    let requests = Requests::default();
    let kept = Arc::clone(&requests);
    let client = client(move |operation, fields| {
        kept.lock().unwrap().push((operation, fields.clone()));
        Ok(if operation == ENCRYPT {
            vec![
                key("key"),
                bytes(DATA, "encrypted"),
                tag(),
                fields[&IV].clone(),
            ]
        } else {
            vec![key("key"), bytes(DATA, "plaintext")]
        })
    });
    (client, requests)
}

#[rstest]
#[case::default_12_byte_iv(12)]
#[case::a_16_byte_iv(16)]
fn testEncryptAndDecryptSendAuthenticatedRequests(#[case] iv_length: u8) {
    let (client, requests) = recording_client();
    let cipher = aead(i64::from(iv_length)).unwrap();
    let encrypted = cipher
        .encrypt(&*client, b"key", b"plaintext", b"aad")
        .unwrap();
    let header = [HEADER, &[iv_length]].concat();
    let iv_length = usize::from(iv_length);
    assert_eq!("key", encrypted.key_id.to_string_lossy());
    assert_eq!(header, &encrypted.blob.as_bytes()[..HEADER_LENGTH]);
    assert_eq!(
        HEADER_LENGTH + iv_length + TAG_LENGTH_BYTES + "encrypted".len(),
        encrypted.blob.as_bytes().len()
    );
    assert_eq!(
        b"plaintext",
        &*cipher.decrypt(&*client, &encrypted, b"aad").unwrap()
    );

    let requests = requests.lock().unwrap();
    let operations: Vec<i64> = requests.iter().map(|(operation, _)| *operation).collect();
    assert_eq!(vec![ENCRYPT, DECRYPT], operations);
    for (_, fields) in requests.iter() {
        assert_eq!(b"key", &*fields[&UNIQUE_IDENTIFIER].value);
        assert_eq!([&*header, b"aad"].concat(), fields[&AAD].value);
        assert_eq!(iv_length, fields[&IV].value.len());
        let parameters = ttlv::children(
            &fields[&CRYPTOGRAPHIC_PARAMETERS],
            CRYPTOGRAPHIC_PARAMETERS,
            ProtocolVersion::Version20,
        );
        let numbers: Vec<(u32, i64)> = parameters
            .unwrap()
            .iter()
            .map(|item| (item.tag, ttlv::number(item, item.tag, item.kind).unwrap()))
            .collect();
        assert_eq!(
            vec![
                (BLOCK_CIPHER_MODE, 9),
                (CRYPTOGRAPHIC_ALGORITHM, 3),
                (IV_LENGTH, i64::try_from(iv_length * 8).unwrap()),
                (TAG_LENGTH, 16),
            ],
            numbers
        );
    }
    assert_eq!(b"plaintext", &*requests[0].1[&DATA].value);
    assert_eq!(b"encrypted", &*requests[1].1[&DATA].value);
    assert_eq!(tag(), requests[1].1[&TAG]);
    assert_eq!(requests[0].1[&IV], requests[1].1[&IV]);
}

#[test]
fn testTheDefaultIvLengthIsTwelveBytes() {
    let client = client(|_, _| Ok(vec![key("key"), bytes(DATA, "x"), tag()]));
    let encrypted = default_aead().encrypt(&*client, b"key", b"x", b"").unwrap();
    assert_eq!(12, encrypted.blob.as_bytes()[HEADER_LENGTH - 1]);
}

#[rstest]
#[case::from_12_to_16_bytes(12, 16)]
#[case::from_16_to_12_bytes(16, 12)]
fn testTheStoredIvLengthIsReadAfterTheConfiguredOneChanges(
    #[case] old_length: i64,
    #[case] new_length: i64,
) {
    let (client, requests) = recording_client();
    let ciphertext = aead(old_length)
        .unwrap()
        .encrypt(&*client, b"key", b"plaintext", b"aad")
        .unwrap();
    let decrypted = aead(new_length)
        .unwrap()
        .decrypt(&*client, &ciphertext, b"aad");
    assert_eq!(b"plaintext", &*decrypted.unwrap());
    let requests = requests.lock().unwrap();
    assert_eq!(requests[0].1[&IV], requests[1].1[&IV]);
    assert_eq!(requests[0].1[&AAD], requests[1].1[&AAD]);
}

#[rstest]
#[case::shorter_than_a_header_and_a_tag(&[HEADER, b"\x0C"])]
#[case::unknown_format(&[b"\x02", &HEADER[1..], b"\x0C", &[b'i'; 12], &[b't'; 16]])]
#[case::another_algorithm(&[&b"\x01\0\0\0\x1E\0\0\0\x09\x0C"[..], &[b'i'; 12], &[b't'; 16]])]
#[case::another_mode(&[&b"\x01\0\0\0\x03\x80\0\0\x02\x0C"[..], &[b'i'; 12], &[b't'; 16]])]
#[case::iv_shorter_than_12_bytes(&[HEADER, b"\x0B", &[b'i'; 11], &[b't'; 16]])]
#[case::truncated_iv(&[HEADER, b"\x10", &[b'i'; 12], &[b't'; 16]])]
fn testMalformedCiphertextIsRejectedBeforeARequest(#[case] blob: &[&[u8]]) {
    let client = client(|_, _| panic!("No request should be sent."));
    let ciphertext = Ciphertext::new(blob.concat(), "key");
    assert_throws(
        DECRYPTION_FAILED,
        default_aead().decrypt(&*client, &ciphertext, b"aad"),
    );
}

#[test]
fn testEncryptRejectsTooLongCiphertext() {
    let client = client(|_, _| Ok(vec![key("key"), bytes(DATA, "too long"), tag()]));
    assert_throws_message(
        RUNTIME,
        "KMIP returned invalid authenticated ciphertext.",
        default_aead().encrypt(&*client, b"key", b"x", b"aad"),
    );
}

#[rstest]
#[case::missing_tag(
    vec![key("key"), bytes(DATA, "x")],
    "Missing KMIP response payload field."
)]
#[case::short_tag(
    vec![key("key"), bytes(DATA, "x"), bytes(TAG, "t")],
    "KMIP returned invalid authenticated ciphertext."
)]
#[case::another_key_identifier(
    vec![key("another-key"), bytes(DATA, "x"), tag()],
    "KMIP returned a different key identifier."
)]
#[case::empty_key_identifier(
    vec![key(""), bytes(DATA, "x"), tag()],
    "KMIP returned a different key identifier."
)]
#[case::changed_iv(
    vec![key("key"), bytes(DATA, "x"), tag(), bytes(IV, "i".repeat(12))],
    "KMIP returned a different encryption IV."
)]
fn testEncryptRejectsMissingOrAlteredFields(#[case] answer: Vec<Item>, #[case] message: &str) {
    let client = client(move |_, _| Ok(answer.clone()));
    assert_throws_message(
        RUNTIME,
        message,
        default_aead().encrypt(&*client, b"key", b"x", b"aad"),
    );
}

#[test]
fn testDecryptRejectsAnotherKeyIdentifier() {
    let client = client(|_, _| Ok(vec![key("another-key"), bytes(DATA, "x")]));
    assert_throws_message(
        RUNTIME,
        "KMIP returned a different key identifier.",
        default_aead().decrypt(&*client, &ciphertext("x"), b"aad"),
    );
}

#[test]
fn testDecryptRejectsAChangedPlaintextLength() {
    let client = client(|_, _| Ok(vec![key("key"), bytes(DATA, "longer")]));
    assert_throws_message(
        RUNTIME,
        "KMIP returned invalid plaintext length.",
        default_aead().decrypt(&*client, &ciphertext("x"), b"aad"),
    );
}

#[rstest]
#[case::too_short(11)]
#[case::too_long(256)]
fn testInvalidIvLengthIsRejected(#[case] length: i64) {
    assert_throws_message(
        INVALID_ARGUMENT,
        "The KMIP AES-GCM IV length must be between 12 and 255 bytes.",
        aead(length),
    );
}
