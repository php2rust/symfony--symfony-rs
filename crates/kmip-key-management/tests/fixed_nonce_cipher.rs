//! The checks that `AesGcmSivTest` and `ChaCha20Poly1305Test` have in
//! common: upstream repeats them for each cipher.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_rustfony_kmip_key_management::kmip::request_client_interface::{
    AAD, CRYPTOGRAPHIC_PARAMETERS, DATA, ENCRYPT, IV, TAG,
};
use php2rs_rustfony_kmip_key_management::kmip::{Item, RequestClientInterface, ttlv};
use php2rs_rustfony_kmip_key_management::{KmipKms, KmipKmsFactory};
use symfony_key_management::exception::{DECRYPTION_FAILED, INVALID_ARGUMENT, RUNTIME, Result};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};

use crate::support::{
    assert_throws, assert_throws_message, authenticated_client, bytes, client, dsn, hex, key,
    kmip_dsn, plaintext, tag,
};

/// The parameters of AES-GCM with an IV of 16 bytes.
const AES_GCM_PARAMETERS: &str = "42001105000000040000000900000000\
    42002805000000040000000300000000\
    4200cd02000000040000008000000000\
    4200ce02000000040000001000000000";
/// The start of a ciphertext of AES-GCM with an IV of 12 bytes.
pub const AES_GCM_HEADER: &[u8] = b"\x01\0\0\0\x03\0\0\0\x09\x0C";

/// A cipher whose IV has 12 bytes.
#[derive(Debug, Clone, Copy)]
pub struct Cipher {
    /// The option of the DSN.
    pub name: &'static str,
    pub mode: Option<&'static str>,
    /// The start of its ciphertexts.
    pub header: &'static [u8],
    /// Its Cryptographic Parameters, with their tag.
    pub parameters: &'static str,
    /// The name in the messages.
    pub title: &'static str,
}

impl Cipher {
    pub fn kms(&self, client: Arc<dyn RequestClientInterface>) -> KmipKms {
        self.kms_with(client, 12).unwrap()
    }

    fn kms_with(&self, client: Arc<dyn RequestClientInterface>, length: i64) -> Result<KmipKms> {
        KmipKms::new(
            client,
            length,
            self.name.as_bytes(),
            self.mode.map(str::as_bytes),
        )
    }

    /// The parameters without the tag and the length of their structure.
    pub fn parameters(&self) -> &'static str {
        &self.parameters[16..]
    }

    /// The options of a DSN that select the cipher.
    fn dsn(&self, more: &str) -> String {
        let vendor_mode = self.mode.map(|mode| format!("&mode={mode}"));
        format!(
            "kmip://localhost?cert=a&key=b&version=2.0&cipher={}{}{more}",
            self.name,
            vendor_mode.unwrap_or_default()
        )
    }

    pub fn sends_independent_cryptographic_parameters(self) {
        let client = client(move |operation, fields| {
            let parameters = ttlv::encode(
                CRYPTOGRAPHIC_PARAMETERS,
                ttlv::STRUCTURE,
                &fields[&CRYPTOGRAPHIC_PARAMETERS].value,
            );
            assert_eq!(self.parameters, hex(&parameters?));
            assert_eq!([self.header, b"aad\0bytes"].concat(), fields[&AAD].value);
            assert_eq!(12, fields[&IV].value.len());
            let data = if operation == ENCRYPT {
                "encrypted"
            } else {
                "plaintext"
            };
            Ok(vec![key("key"), bytes(DATA, data), tag()])
        });
        let kms = self.kms(client);
        let encrypted = kms.encrypt(b"key", b"plaintext", b"aad\0bytes").unwrap();
        assert_eq!(self.header, &encrypted.blob.as_bytes()[..10]);
        assert_eq!(
            b"plaintext",
            &*kms.decrypt(&encrypted, b"aad\0bytes").unwrap()
        );
    }

    pub fn is_selected_by_the_factory(&self) {
        let kms = KmipKmsFactory.create_kms(&dsn(&self.dsn(""))).unwrap();
        let encrypted = kms
            .cipher()
            .encrypt(&*authenticated_client(None), b"key", b"plaintext", b"aad")
            .unwrap();
        assert!(encrypted.blob.as_bytes().starts_with(self.header));
    }

    pub fn round_trips(&self, plaintext: &[u8]) {
        let kms = self.kms(authenticated_client(None));
        let encrypted = kms.encrypt(b"key", plaintext, b"aad").unwrap();
        assert!(encrypted.blob.as_bytes().starts_with(self.header));
        assert_eq!(plaintext, kms.decrypt(&encrypted, b"aad").unwrap());
        assert_ne!(
            encrypted.blob,
            kms.encrypt(b"key", plaintext, b"aad").unwrap().blob
        );
    }

    /// Decrypts, with this cipher selected, what `other` encrypted.
    fn reads(&self, client: Arc<dyn RequestClientInterface>, other: &KmipKms) {
        let encrypted = other
            .encrypt(b"key", b"existing plaintext", b"aad")
            .unwrap();
        assert_eq!(
            b"existing plaintext",
            &*self.kms(client).decrypt(&encrypted, b"aad").unwrap()
        );
    }

    pub fn reads_aes_gcm(&self) {
        let client = authenticated_client(Some(AES_GCM_PARAMETERS));
        let other = KmipKms::new(Arc::clone(&client), 16, b"aes-gcm", None).unwrap();
        self.reads(client, &other);
    }

    pub fn reads_cipher(&self, other: &Self) {
        let client = authenticated_client(Some(other.parameters()));
        self.reads(Arc::clone(&client), &other.kms(client));
    }

    pub fn is_read_after_selecting_aes_gcm(&self) {
        let client = authenticated_client(Some(self.parameters()));
        let encrypted = self
            .kms(Arc::clone(&client))
            .encrypt(b"key", b"plaintext", b"aad")
            .unwrap();
        assert!(encrypted.blob.as_bytes().starts_with(self.header));
        let kms = KmipKms::new(client, 16, b"aes-gcm", self.mode.map(str::as_bytes)).unwrap();
        assert_eq!(b"plaintext", &*kms.decrypt(&encrypted, b"aad").unwrap());
    }

    pub fn rejects_tampering(&self, offset: Option<usize>, aad: &str) {
        let kms = self.kms(authenticated_client(None));
        let encrypted = kms.encrypt(b"key", b"plaintext", b"aad").unwrap();
        let mut blob = encrypted.blob.as_bytes().to_vec();
        assert!(blob.starts_with(self.header));
        if let Some(offset) = offset {
            blob[offset] ^= 1;
        }
        assert_throws(
            DECRYPTION_FAILED,
            kms.decrypt(&Ciphertext::new(blob, "key"), aad.as_bytes()),
        );
    }

    pub fn wraps_data_keys(&self) {
        let kms = self.kms(authenticated_client(None));
        let generated = kms.generate_data_key(b"key", 32, b"aad").unwrap();
        let data_key = plaintext(&generated);
        assert!(generated.wrapped.blob.as_bytes().starts_with(self.header));
        let unwrapped = kms.unwrap_data_key(&generated.wrapped, b"aad").unwrap();
        assert_eq!(data_key, plaintext(&unwrapped));
        let wrapped = kms.wrap_data_key(b"key", &data_key, b"aad").unwrap();
        assert_eq!(data_key, kms.decrypt(&wrapped, b"aad").unwrap());
    }

    pub fn rejects_response(self, fault: Fault) {
        let client = client(move |_, fields| {
            assert_eq!([self.header, b"aad"].concat(), fields[&AAD].value);
            Ok(fault.answer())
        });
        assert_throws_message(
            RUNTIME,
            fault.message(),
            self.kms(client).encrypt(b"key", b"x", b"aad"),
        );
    }

    pub fn rejects_iv_length_option(&self) {
        assert_throws_message(
            INVALID_ARGUMENT,
            "The \"iv_length\" option is only supported with \"aes-gcm\".",
            KmipKmsFactory.create_kms(&dsn(&self.dsn("&iv_length=16"))),
        );
    }

    pub fn requires_a_twelve_byte_nonce(&self) {
        let message = format!("The KMIP \"{}\" IV length must be 12 bytes.", self.title);
        assert_throws_message(
            INVALID_ARGUMENT,
            &message,
            self.kms_with(authenticated_client(None), 16),
        );
    }
}

/// What is wrong in an answer to an encryption.
#[derive(Debug, Clone, Copy)]
pub enum Fault {
    MissingTag,
    ShortTag,
    WrongKey,
    WrongIv,
    WrongLength,
}

impl Fault {
    fn answer(self) -> Vec<Item> {
        let data = bytes(DATA, "x");
        match self {
            Self::MissingTag => vec![key("key"), data],
            Self::ShortTag => vec![key("key"), data, bytes(TAG, "t")],
            Self::WrongKey => vec![key("other"), data, tag()],
            Self::WrongIv => vec![key("key"), data, tag(), bytes(IV, "")],
            Self::WrongLength => vec![key("key"), bytes(DATA, ""), tag()],
        }
    }

    const fn message(self) -> &'static str {
        match self {
            Self::MissingTag => "Missing KMIP response payload field.",
            Self::ShortTag | Self::WrongLength => "KMIP returned invalid authenticated ciphertext.",
            Self::WrongKey => "KMIP returned a different key identifier.",
            Self::WrongIv => "KMIP returned a different encryption IV.",
        }
    }
}

pub fn cipher_option_must_be_a_string() {
    let dsn = kmip_dsn(
        "localhost",
        [
            ("cert", "a".into()),
            ("key", "b".into()),
            ("version", "2.0".into()),
            ("cipher", 1.into()),
        ],
    );
    assert_throws_message(
        INVALID_ARGUMENT,
        "The \"cipher\" option of the \"kmip://\" DSN must be a string.",
        KmipKmsFactory.create_kms(&dsn),
    );
}

pub fn cipher_option_must_be_scalar() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "The \"cipher\" option of the \"kmip://\" DSN must be scalar.",
        KmipKmsFactory.create_kms(&dsn(
            "kmip://localhost?cert=a&key=b&version=2.0&cipher[]=unknown",
        )),
    );
}

pub fn an_explicit_aes_gcm_selection_keeps_the_default_cipher() {
    let kms = KmipKmsFactory
        .create_kms(&dsn(
            "kmip://localhost?cert=a&key=b&version=2.0&cipher=aes-gcm",
        ))
        .unwrap();
    let encrypted = kms
        .cipher()
        .encrypt(&*authenticated_client(None), b"key", b"plaintext", b"aad")
        .unwrap();
    assert!(encrypted.blob.as_bytes().starts_with(AES_GCM_HEADER));
}
