//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\AesGcmSivTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/AesGcmSivTest.php

use php2rs_rustfony_kmip_key_management::{KmipKms, KmipKmsFactory};
use rstest::rstest;
use symfony_key_management::exception::{DECRYPTION_FAILED, INVALID_ARGUMENT};
use symfony_key_management::{Ciphertext, DecrypterInterface as _, EncrypterInterface as _};

use crate::cha_cha20_poly1305_test;
use crate::fixed_nonce_cipher::{self, AES_GCM_HEADER, Cipher, Fault};
use crate::support::{
    assert_throws, assert_throws_message, authenticated_client, client, dsn, hex,
};

const CIPHER: Cipher = Cipher {
    name: "aes-gcm-siv",
    mode: Some("0x80000002"),
    header: b"\x01\0\0\0\x03\x80\0\0\x02\x0C",
    parameters: "42002b01000000204200110500000004800000020000000042002805000000040000000300000000",
    title: "AES-GCM-SIV",
};

#[test]
fn testSelectedCipherSendsIndependentCryptographicParameters() {
    CIPHER.sends_independent_cryptographic_parameters();
}

#[test]
fn testFactorySelectsTheCipher() {
    CIPHER.is_selected_by_the_factory();
}

#[rstest]
#[case::empty(b"")]
#[case::binary(b"plain\0\xFFtext")]
fn testBinaryAndEmptyPlaintextRoundTrip(#[case] plaintext: &[u8]) {
    CIPHER.round_trips(plaintext);
}

#[test]
fn testExistingAesGcmCiphertextRemainsReadable() {
    CIPHER.reads_aes_gcm();
}

#[test]
fn testExistingChaCha20Poly1305CiphertextRemainsReadable() {
    CIPHER.reads_cipher(&cha_cha20_poly1305_test::CIPHER);
}

#[test]
fn testStoredCipherIsReadAfterSelectingAesGcm() {
    CIPHER.is_read_after_selecting_aes_gcm();
}

#[rstest]
#[case::format(Some(0), "aad")]
#[case::algorithm(Some(4), "aad")]
#[case::mode(Some(8), "aad")]
#[case::nonce_length(Some(9), "aad")]
#[case::nonce(Some(10), "aad")]
#[case::tag(Some(22), "aad")]
#[case::encrypted_data(Some(38), "aad")]
#[case::wrong_aad(None, "wrong")]
#[case::missing_aad(None, "")]
fn testTamperedCiphertextAndAssociatedDataAreRejected(
    #[case] offset: Option<usize>,
    #[case] aad: &str,
) {
    CIPHER.rejects_tampering(offset, aad);
}

#[test]
fn testDataKeyWrappingUsesTheSelectedCipher() {
    CIPHER.wraps_data_keys();
}

#[rstest]
#[case::missing_tag(Fault::MissingTag)]
#[case::short_tag(Fault::ShortTag)]
#[case::wrong_key(Fault::WrongKey)]
#[case::wrong_iv(Fault::WrongIv)]
#[case::wrong_length(Fault::WrongLength)]
fn testMalformedResponsesAreRejected(#[case] fault: Fault) {
    CIPHER.rejects_response(fault);
}

#[test]
fn testIvLengthOptionIsRejectedForTheFixedNonceCipher() {
    CIPHER.rejects_iv_length_option();
}

#[rstest]
#[case::first_extension("0x80000000", "80000000")]
#[case::last_extension("0x8FFFFFFF", "8fffffff")]
#[case::lowercase_hex("0x8abcdef0", "8abcdef0")]
#[case::another_vendor("0x80001234", "80001234")]
fn testVendorModeIsEncodedWithoutDependingOnNativeIntegerSize(
    #[case] mode: &str,
    #[case] expected: &str,
) {
    let client = authenticated_client(None);
    let kms = KmipKmsFactory
        .create_kms(&dsn(&format!(
            "kmip://localhost?cert=a&key=b&version=2.0&cipher=aes-gcm-siv&mode={mode}"
        )))
        .unwrap();
    let encrypted = kms
        .cipher()
        .encrypt(&*client, b"key", b"plaintext", b"aad")
        .unwrap();
    assert_eq!(expected, hex(&encrypted.blob.as_bytes()[5..9]));
    let decrypted = kms.cipher().decrypt(&*client, &encrypted, b"aad");
    assert_eq!(b"plaintext", &*decrypted.unwrap());
}

#[rstest]
#[case::missing("", "requires a vendor mode")]
#[case::empty("&mode=", "must be a hexadecimal value")]
#[case::standard_gcm("&mode=0x00000009", "must be a hexadecimal value")]
#[case::below_extension_range("&mode=0x7FFFFFFF", "must be a hexadecimal value")]
#[case::above_extension_range("&mode=0x90000000", "must be a hexadecimal value")]
#[case::too_long("&mode=0x800000002", "must be a hexadecimal value")]
#[case::invalid_hex("&mode=0x8000000G", "must be a hexadecimal value")]
#[case::decimal("&mode=2147483650", "must be a hexadecimal value")]
#[case::array("&mode[]=0x80000002", "must be scalar")]
fn testInvalidVendorModeIsRejectedBeforeConnecting(#[case] option: &str, #[case] message: &str) {
    let dsn = dsn(&format!(
        "kmip://localhost?cert=a&key=b&version=2.0&cipher=aes-gcm-siv{option}"
    ));
    assert_throws_message(INVALID_ARGUMENT, message, KmipKmsFactory.create_kms(&dsn));
}

#[rstest]
#[case::no_configured_mode(None)]
#[case::different_configured_mode(Some("0x80001234"))]
fn testAnUnconfiguredVendorModeIsRejectedBeforeARequest(#[case] mode: Option<&str>) {
    let client = client(|_, _| panic!("An unconfigured mode must not reach the server."));
    let kms = KmipKms::new(client, 12, b"aes-gcm", mode.map(str::as_bytes)).unwrap();
    let blob = [CIPHER.header, &[b'i'; 12], &[b't'; 16], b"x"].concat();
    assert_throws(
        DECRYPTION_FAILED,
        kms.decrypt(&Ciphertext::new(blob, "key"), b"aad"),
    );
}

/// Decrypts a ciphertext of the cipher with a KMS that selects another one,
/// whose ciphertexts begin with `header`.
#[track_caller]
fn assert_vendor_decryption(options: &str, parameters: Option<&'static str>, header: &[u8]) {
    let client = authenticated_client(parameters);
    let encrypted = CIPHER
        .kms(client.clone())
        .encrypt(b"key", b"plaintext", b"aad")
        .unwrap();
    let kms = KmipKmsFactory
        .create_kms(&dsn(&format!(
            "kmip://localhost?cert=a&key=b&version=2.0{options}&mode=0x80000002"
        )))
        .unwrap();
    let decrypted = kms.cipher().decrypt(&*client, &encrypted, b"aad");
    assert_eq!(b"plaintext", &*decrypted.unwrap());
    let encrypted = kms
        .cipher()
        .encrypt(&*client, b"key", b"new plaintext", b"aad")
        .unwrap();
    assert!(encrypted.blob.as_bytes().starts_with(header));
}

#[test]
fn testFactoryCanKeepVendorDecryptionEnabledWhenSelectingAesGcm() {
    assert_vendor_decryption("", None, AES_GCM_HEADER);
}

#[test]
fn testFactoryCanKeepVendorDecryptionEnabledWhenSelectingChaCha20Poly1305() {
    assert_vendor_decryption(
        "&cipher=chacha20-poly1305",
        Some(CIPHER.parameters()),
        cha_cha20_poly1305_test::CIPHER.header,
    );
}

#[test]
fn testCipherOptionMustBeAString() {
    fixed_nonce_cipher::cipher_option_must_be_a_string();
}

#[test]
fn testCipherOptionMustBeScalar() {
    fixed_nonce_cipher::cipher_option_must_be_scalar();
}

#[test]
fn testTheCipherRequiresATwelveByteNonce() {
    CIPHER.requires_a_twelve_byte_nonce();
}

#[test]
fn testAnExplicitAesGcmSelectionKeepsTheDefaultCipher() {
    fixed_nonce_cipher::an_explicit_aes_gcm_selection_keeps_the_default_cipher();
}
