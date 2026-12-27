//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\ChaCha20Poly1305Test.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/ChaCha20Poly1305Test.php

use rstest::rstest;

use crate::fixed_nonce_cipher::{self, Cipher, Fault};

pub const CIPHER: Cipher = Cipher {
    name: "chacha20-poly1305",
    mode: None,
    header: b"\x01\0\0\0\x1E\0\0\0\0\x0C",
    parameters: "42002b010000001042002805000000040000001e00000000",
    title: "ChaCha20-Poly1305",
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
