//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\KmipIntegrationTest.php.
//!
//! The tests need a server: `KMIP_TEST_HOST` and the other `KMIP_TEST_*`
//! variables name it and the files of its clients, which
//! `fixtures/pykmip/generate-certs.sh` makes. Without the variables they do
//! nothing. Upstream runs them with `PyKMIP` (`KMIP_TEST_SERVER=pykmip`) and
//! with Eviden's KMS (`KMIP_TEST_SERVER=eviden`); the first one knows
//! neither KMIP 2.1 nor the other two ciphers.
//!
//! ```sh
//! f=/tmp/pykmip; c=$f/certs
//! crates/kmip-key-management/tests/fixtures/pykmip/generate-certs.sh $f
//! docker run -d --name kmip -p 127.0.0.1:5696:5696 -v $c:/kmip/certs:ro -v $f/data:/kmip/data \
//!     -v $f/policies:/kmip/policies:ro -v $f/server.conf:/kmip/server.conf:ro \
//!     --entrypoint pykmip-server \
//!     biska/pykmip@sha256:b8790203e68ee512fc8d5d9e7ebaec137aae29d8a4683be5f6563131d770e36c \
//!     -f /kmip/server.conf -l /tmp/server.log
//! KMIP_TEST_HOST=127.0.0.1 KMIP_TEST_PEER_NAME=localhost KMIP_TEST_SERVER=pykmip \
//!     KMIP_TEST_CA=$c/ca.crt KMIP_TEST_CERT=$c/client.crt KMIP_TEST_KEY=$c/client.key \
//!     KMIP_TEST_OTHER_CERT=$c/other.crt KMIP_TEST_OTHER_KEY=$c/other.key \
//!     KMIP_TEST_NO_EKU_CERT=$c/no-eku.crt KMIP_TEST_NO_EKU_KEY=$c/no-eku.key \
//!     KMIP_TEST_ENCRYPTED_KEY=$c/client-encrypted.key KMIP_TEST_KEY_PASSPHRASE=test-passphrase \
//!     cargo test -p symfony-kmip-key-management
//! ```
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/KmipIntegrationTest.php

use std::cell::RefCell;
use std::env;
use std::sync::Arc;

use php2rs_compatibility_tools::value::url::{hex2bin, http_build_query};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_kmip_key_management::kmip::request_client_interface::{
    CRYPTOGRAPHIC_ALGORITHM, UNIQUE_IDENTIFIER,
};
use php2rs_rustfony_kmip_key_management::kmip::stream_transport::Files;
use php2rs_rustfony_kmip_key_management::kmip::{
    Fields, OperationFailed, ProtocolClient, ProtocolVersion, RequestClientInterface as _,
    StreamTransport, ttlv,
};
use php2rs_rustfony_kmip_key_management::{KmipKms, KmipKmsFactory};
use symfony_key_management::crypto::random_bytes;
use symfony_key_management::exception::{DECRYPTION_FAILED, KEY_NOT_FOUND, RUNTIME, Result, is_a};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, Dsn,
    EncrypterInterface as _, EnvelopeDecrypterInterface as _, EnvelopeEncrypter,
    EnvelopeEncrypterInterface as _,
};

use crate::support::{assert_throws, assert_throws_message, plaintext};

const TAG_ATTRIBUTE: u32 = 0x42_0008;
const TAG_ATTRIBUTE_NAME: u32 = 0x42_000a;
const TAG_ATTRIBUTE_VALUE: u32 = 0x42_000b;
const TAG_BATCH_ITEM: u32 = 0x42_000f;
const TAG_CRYPTOGRAPHIC_LENGTH: u32 = 0x42_002a;
const TAG_CRYPTOGRAPHIC_USAGE_MASK: u32 = 0x42_002c;
const TAG_OBJECT_TYPE: u32 = 0x42_0057;
const TAG_OPERATION: u32 = 0x42_005c;
const TAG_PROTOCOL_VERSION: u32 = 0x42_0069;
const TAG_PROTOCOL_VERSION_MAJOR: u32 = 0x42_006a;
const TAG_PROTOCOL_VERSION_MINOR: u32 = 0x42_006b;
const TAG_RESPONSE_MESSAGE: u32 = 0x42_007b;
const TAG_RESPONSE_PAYLOAD: u32 = 0x42_007c;
const TAG_RESULT_STATUS: u32 = 0x42_007f;
const TAG_REVOCATION_REASON: u32 = 0x42_0081;
const TAG_REVOCATION_REASON_CODE: u32 = 0x42_0082;
const TAG_TEMPLATE_ATTRIBUTE: u32 = 0x42_0091;
const TAG_ATTRIBUTES: u32 = 0x42_0125;
const OPERATION_CREATE: i64 = 0x01;
const OPERATION_ACTIVATE: i64 = 0x12;
const OPERATION_REVOKE: i64 = 0x13;
const OPERATION_DESTROY: i64 = 0x14;
const OPERATION_DISCOVER_VERSIONS: i64 = 0x1e;
const STATUS_SUCCESS: i64 = 0;
const REASON_PERMISSION_DENIED: i64 = 0x0c;
const REASON_AUTHENTICATION_NOT_SUCCESSFUL: i64 = 3;
const REASON_INVALID_MESSAGE: i64 = 4;
const REASON_GENERAL_FAILURE: i64 = 0x100;
const AES_ALGORITHM: i64 = 3;
const CHACHA20_POLY1305_ALGORITHM: i64 = 0x1e;
const AES_KEY_LENGTH_BITS: i64 = 256;
const OBJECT_TYPE_SYMMETRIC_KEY: i64 = 2;
const USAGE_ENCRYPT_ONLY: i64 = 4;
const USAGE_ENCRYPT_AND_DECRYPT: i64 = 12;
const REVOCATION_REASON_UNSPECIFIED: i64 = 1;
const BULK_PAYLOAD_REPETITIONS: usize = 8192;
const CIPHERTEXT_HEADER_LENGTH: usize = 9;
const AUTHENTICATION_TAG_LENGTH: usize = 16;

/// `getenv($name)`, when it is not empty.
fn variable(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

fn is_eviden() -> bool {
    variable("KMIP_TEST_SERVER").is_some_and(|server| server == "eviden")
}

/// A version, a cipher and the length of its IV.
#[derive(Debug, Clone, Copy)]
struct Configuration {
    version: ProtocolVersion,
    cipher: &'static str,
    iv_length: u8,
}

/// AES-GCM in version 2.0.
const DEFAULT: Configuration = Configuration {
    version: ProtocolVersion::Version20,
    cipher: "aes-gcm",
    iv_length: 12,
};

impl Configuration {
    /// Those that the server knows.
    fn all() -> Vec<Self> {
        let mut all = vec![Self {
            iv_length: 16,
            ..DEFAULT
        }];
        for version in supported_versions() {
            for cipher in ["aes-gcm", "chacha20-poly1305", "aes-gcm-siv"] {
                if is_eviden() || cipher == "aes-gcm" {
                    all.push(Self {
                        version,
                        cipher,
                        ..DEFAULT
                    });
                }
            }
        }
        all
    }

    fn algorithm(self) -> i64 {
        if self.cipher == "chacha20-poly1305" {
            CHACHA20_POLY1305_ALGORITHM
        } else {
            AES_ALGORITHM
        }
    }

    /// The start of a ciphertext.
    fn header(self) -> Vec<u8> {
        let header = match self.cipher {
            "aes-gcm" => "010000000300000009",
            "chacha20-poly1305" => "010000001e00000000",
            _ => "010000000380000002",
        };
        let mut header = hex2bin(header.as_bytes()).unwrap();
        header.push(self.iv_length);
        header
    }

    /// The other one of the two lengths.
    const fn other_iv_length(self) -> u8 {
        if self.iv_length == 12 { 16 } else { 12 }
    }
}

fn supported_versions() -> Vec<ProtocolVersion> {
    if is_eviden() {
        ProtocolVersion::CASES.to_vec()
    } else {
        vec![ProtocolVersion::Version14, ProtocolVersion::Version20]
    }
}

struct Key {
    protocol: ProtocolClient,
    id: Vec<u8>,
    is_active: bool,
}

/// `setUp()`. The keys that a test made are destroyed at its end.
struct Server {
    host: String,
    port: i64,
    files: [String; 3],
    peer_name: String,
    keys: RefCell<Vec<Key>>,
}

/// The options of a DSN that a test changes: `None` takes one away.
type Options<'a> = [(&'a str, Option<&'a str>)];

impl Server {
    fn new() -> Option<Self> {
        let Some(host) = variable("KMIP_TEST_HOST") else {
            eprintln!("skipped: KMIP_TEST_HOST is not set");
            return None;
        };
        let required = |name: &str| variable(name).unwrap_or_else(|| panic!("{name} is required."));
        let port = variable("KMIP_TEST_PORT").map_or(5696, |port| port.parse().unwrap());
        Some(Self {
            host,
            port,
            files: ["CERT", "KEY", "CA"].map(|name| required(&format!("KMIP_TEST_{name}"))),
            peer_name: required("KMIP_TEST_PEER_NAME"),
            keys: RefCell::default(),
        })
    }

    fn transport(&self, authority: &str) -> StreamTransport {
        let [certificate, private_key, _] = &self.files;
        let files = Files {
            client_certificate: certificate.as_str().into(),
            client_private_key: private_key.as_str().into(),
            certificate_authority: Some(authority.into()),
        };
        StreamTransport::new(
            self.host.as_str(),
            self.port,
            files,
            self.peer_name.as_str(),
            None,
            10.0,
        )
    }

    fn protocol(&self, version: ProtocolVersion) -> ProtocolClient {
        ProtocolClient::new(self.transport(&self.files[2]), version, None, None)
    }

    fn kms(&self, configuration: Configuration) -> KmipKms {
        self.kms_with(configuration, &[], "")
    }

    fn kms_with(
        &self,
        configuration: Configuration,
        changes: &Options<'_>,
        credentials: &str,
    ) -> KmipKms {
        let [certificate, private_key, authority] = &self.files;
        let iv_length = configuration.iv_length.to_string();
        let mut options = PhpArray::from_iter(
            [
                ("cipher", configuration.cipher),
                ("version", configuration.version.value()),
                ("cert", certificate),
                ("key", private_key),
                ("ca", authority),
                ("peer_name", &self.peer_name),
            ]
            .map(|(name, value)| (name, Value::from(value))),
        );
        if configuration.cipher == "aes-gcm" {
            options.insert("iv_length", Value::from(iv_length));
        }
        if is_eviden() {
            options.insert("mode", Value::from("0x80000002"));
        }
        for &(name, value) in changes {
            options.insert(name, value.map_or(Value::Null, Value::from));
        }
        let query = http_build_query(&options, b"&").unwrap();
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let dsn = format!(
            "kmip://{credentials}{host}:{}?{}",
            self.port,
            String::from_utf8(query).unwrap()
        );
        let dsn = Dsn::from_string(dsn.as_bytes()).unwrap();
        KmipKmsFactory.create_kms(&dsn).unwrap()
    }

    /// `createKms()`: a new key and a KMS.
    fn create_kms(&self, configuration: Configuration) -> (Vec<u8>, KmipKms) {
        let key_id = self.provision_key(configuration, USAGE_ENCRYPT_AND_DECRYPT, true);
        (key_id, self.kms(configuration))
    }

    /// `provisionKey()`.
    fn provision_key(&self, configuration: Configuration, usage: i64, activate: bool) -> Vec<u8> {
        let protocol = self.protocol(configuration.version);
        let object_type = ttlv::integer(
            TAG_OBJECT_TYPE,
            OBJECT_TYPE_SYMMETRIC_KEY,
            ttlv::ENUMERATION,
        );
        let attributes = attributes(configuration, usage);
        let created = protocol
            .request(
                OPERATION_CREATE,
                &[object_type.unwrap(), attributes].concat(),
            )
            .unwrap();
        let id = created[&UNIQUE_IDENTIFIER].value.clone();
        if activate {
            let id = ttlv::text(UNIQUE_IDENTIFIER, &id).unwrap();
            protocol.request(OPERATION_ACTIVATE, &id).unwrap();
        }
        self.keys.borrow_mut().push(Key {
            protocol,
            id: id.clone(),
            is_active: activate,
        });
        id
    }

    fn revoke_key(&self, id: &[u8]) {
        let mut keys = self.keys.borrow_mut();
        let key = keys.iter_mut().find(|key| key.id == id).unwrap();
        key.revoke();
    }

    /// `fixtureOption($name)`.
    fn file(name: &str) -> Option<String> {
        let value = variable(name);
        if value.is_none() {
            eprintln!("skipped: {name} is not configured.");
        }
        value
    }
}

impl Key {
    fn revoke(&mut self) {
        let code = ttlv::integer(
            TAG_REVOCATION_REASON_CODE,
            REVOCATION_REASON_UNSPECIFIED,
            ttlv::ENUMERATION,
        );
        let payload = [
            ttlv::text(UNIQUE_IDENTIFIER, &self.id).unwrap(),
            ttlv::structure(TAG_REVOCATION_REASON, &code.unwrap()).unwrap(),
        ];
        self.protocol
            .request(OPERATION_REVOKE, &payload.concat())
            .unwrap();
        self.is_active = false;
    }
}

/// `tearDown()`.
impl Drop for Server {
    fn drop(&mut self) {
        for mut key in self.keys.take().into_iter().rev() {
            if key.is_active {
                key.revoke();
            }
            let id = ttlv::text(UNIQUE_IDENTIFIER, &key.id).unwrap();
            key.protocol.request(OPERATION_DESTROY, &id).unwrap();
        }
    }
}

/// The attributes of a new key.
fn attributes(configuration: Configuration, usage: i64) -> Vec<u8> {
    let attributes = [
        (
            "Cryptographic Algorithm",
            CRYPTOGRAPHIC_ALGORITHM,
            ttlv::ENUMERATION,
            configuration.algorithm(),
        ),
        (
            "Cryptographic Length",
            TAG_CRYPTOGRAPHIC_LENGTH,
            ttlv::INTEGER,
            AES_KEY_LENGTH_BITS,
        ),
        (
            "Cryptographic Usage Mask",
            TAG_CRYPTOGRAPHIC_USAGE_MASK,
            ttlv::INTEGER,
            usage,
        ),
    ];
    if configuration.version != ProtocolVersion::Version14 {
        let attributes = attributes
            .map(|(_, tag, kind, value)| ttlv::integer(tag, value, kind).unwrap())
            .concat();
        return ttlv::structure(TAG_ATTRIBUTES, &attributes).unwrap();
    }
    let attributes = attributes
        .map(|(name, _, kind, value)| {
            let attribute = [
                ttlv::text(TAG_ATTRIBUTE_NAME, name.as_bytes()).unwrap(),
                ttlv::integer(TAG_ATTRIBUTE_VALUE, value, kind).unwrap(),
            ];
            ttlv::structure(TAG_ATTRIBUTE, &attribute.concat()).unwrap()
        })
        .concat();
    ttlv::structure(TAG_TEMPLATE_ATTRIBUTE, &attributes).unwrap()
}

#[track_caller]
fn assert_decryption_fails<T>(result: Result<T>) {
    assert_throws(DECRYPTION_FAILED, result);
}

/// `expectAuthenticationFailure()`.
#[track_caller]
fn assert_authentication_fails<T>(result: Result<T>) {
    if is_eviden() {
        assert_decryption_fails(result);
    } else {
        // PyKMIP reports an invalid tag as General Failure.
        assert_eq!(REASON_GENERAL_FAILURE, failure(result).reason);
    }
}

/// `catch (OperationFailed $e)`.
#[track_caller]
fn failure<T>(result: Result<T>) -> OperationFailed {
    let e = assert_throws(RUNTIME, result);
    OperationFailed::of(&e).unwrap_or_else(|| panic!("no failure of an operation: {e:?}"))
}

/// `expectOperationalFailure()`.
#[track_caller]
fn assert_operational_failure<T>(result: Result<T>) {
    let e = assert_throws(RUNTIME, result);
    assert!(!is_a(&e, DECRYPTION_FAILED), "{e:?}");
}

fn enumeration(fields: &Fields, tag: u32) -> i64 {
    ttlv::number(&fields[&tag], tag, ttlv::ENUMERATION).unwrap()
}

#[test]
fn testServerAdvertisesSupportedVersion() {
    let Some(server) = Server::new() else { return };
    let version = ProtocolVersion::Version20;
    let request = server
        .protocol(version)
        .build_request(OPERATION_DISCOVER_VERSIONS, b"")
        .unwrap();
    let frame = server.transport(&server.files[2]).exchange(&request);
    let root = ttlv::items(&frame.unwrap(), version).unwrap().remove(0);
    let message = ttlv::children(&root, TAG_RESPONSE_MESSAGE, version).unwrap();
    let batch = ttlv::children(&message[1], TAG_BATCH_ITEM, version).unwrap();
    let fields: Fields = batch.into_iter().map(|item| (item.tag, item)).collect();
    assert_eq!(
        OPERATION_DISCOVER_VERSIONS,
        enumeration(&fields, TAG_OPERATION)
    );
    assert_eq!(STATUS_SUCCESS, enumeration(&fields, TAG_RESULT_STATUS));

    let payload = &fields[&TAG_RESPONSE_PAYLOAD];
    let versions: Vec<String> = ttlv::children(payload, TAG_RESPONSE_PAYLOAD, version)
        .unwrap()
        .iter()
        .map(|item| {
            let parts = ttlv::children(item, TAG_PROTOCOL_VERSION, version).unwrap();
            let number = |item, tag| ttlv::number(item, tag, ttlv::INTEGER).unwrap();
            format!(
                "{}.{}",
                number(&parts[0], TAG_PROTOCOL_VERSION_MAJOR),
                number(&parts[1], TAG_PROTOCOL_VERSION_MINOR)
            )
        })
        .collect();
    for expected in supported_versions() {
        assert!(versions.iter().any(|version| version == expected.value()));
    }
}

#[test]
fn testUntrustedServerCertificateFailureIdentifiesTheTlsProblem() {
    let Some(server) = Server::new() else { return };
    let e = assert_throws_message(
        RUNTIME,
        "Could not establish a verified KMIP TLS connection",
        server.transport(&server.files[0]).exchange(b"request"),
    );
    let message = e.message.to_string_lossy();
    assert!(message.contains("certificate verify failed"), "{message}");
    assert!(!message.contains("socket error 0"));
}

#[test]
fn testAuthenticatedEncryptionAndCrossVersionDecryption() {
    let Some(server) = Server::new() else { return };
    for configuration in Configuration::all() {
        let (key_id, kms) = server.create_kms(configuration);
        let bulk = b"\0binary\xFF".repeat(BULK_PAYLOAD_REPETITIONS);
        let aad = b"aad\0bytes";
        for plaintext in [&b""[..], b"x", b"hello\0world", &bulk] {
            let encrypted = kms.encrypt(&key_id, plaintext, aad).unwrap();
            assert_eq!(key_id, encrypted.key_id.as_bytes());
            let blob = encrypted.blob.as_bytes();
            assert!(blob.starts_with(&configuration.header()));
            assert_eq!(plaintext, kms.decrypt(&encrypted, aad).unwrap());
            let without_aad = kms.encrypt(&key_id, plaintext, b"").unwrap();
            assert_eq!(plaintext, kms.decrypt(&without_aad, b"").unwrap());
            let again = kms.encrypt(&key_id, plaintext, aad).unwrap();
            assert_ne!(encrypted.blob, again.blob);
        }
        let encrypted = kms
            .encrypt(&key_id, b"cross-version plaintext", b"context")
            .unwrap();
        for version in supported_versions() {
            let other = server.kms(Configuration {
                version,
                iv_length: 12,
                ..configuration
            });
            assert_eq!(
                b"cross-version plaintext",
                &*other.decrypt(&encrypted, b"context").unwrap()
            );
        }
    }
}

#[test]
fn testStoredCipherAndIvLengthSurviveConfigurationChanges() {
    let Some(server) = Server::new() else { return };
    for configuration in Configuration::all() {
        let (key_id, kms) = server.create_kms(configuration);
        let encrypted = kms
            .encrypt(&key_id, b"selected cipher", b"context")
            .unwrap();
        let other = Configuration {
            cipher: "aes-gcm",
            iv_length: configuration.other_iv_length(),
            ..configuration
        };
        let (aes_key_id, other_kms) = server.create_kms(other);
        let decrypted = other_kms.decrypt(&encrypted, b"context").unwrap();
        assert_eq!(b"selected cipher", &*decrypted);
        let earlier = other_kms
            .encrypt(&aes_key_id, b"earlier AES-GCM ciphertext", b"context")
            .unwrap();
        assert!(earlier.blob.as_bytes().starts_with(&other.header()));
        let decrypted = kms.decrypt(&earlier, b"context").unwrap();
        assert_eq!(b"earlier AES-GCM ciphertext", &*decrypted);
    }
}

#[test]
fn testTamperedCiphertextAndAssociatedDataAreRejected() {
    let Some(server) = Server::new() else { return };
    for configuration in Configuration::all() {
        let (key_id, kms) = server.create_kms(configuration);
        let encrypted = kms
            .encrypt(&key_id, b"authenticated plaintext", b"context")
            .unwrap();
        let blob = encrypted.blob.as_bytes();
        let decrypt =
            |blob: &[u8], key_id: &[u8]| kms.decrypt(&Ciphertext::new(blob, key_id), b"context");
        let changed = |offset: usize, byte: u8| {
            let mut blob = blob.to_vec();
            blob[offset] = byte;
            decrypt(&blob, &key_id)
        };
        let iv = CIPHERTEXT_HEADER_LENGTH + 1;
        let tag = iv + usize::from(configuration.iv_length);
        for offset in [iv, tag, tag + AUTHENTICATION_TAG_LENGTH] {
            assert_authentication_fails(changed(offset, blob[offset] ^ 1));
        }
        // The format, the algorithm and the mode
        for offset in [0, 4, 8] {
            assert_decryption_fails(changed(offset, blob[offset] ^ 1));
        }
        assert_decryption_fails(changed(CIPHERTEXT_HEADER_LENGTH, 0));
        if configuration.cipher == "aes-gcm" {
            assert_authentication_fails(changed(
                CIPHERTEXT_HEADER_LENGTH,
                configuration.other_iv_length(),
            ));
        }

        let (alternate, _) = server.create_kms(configuration);
        assert_authentication_fails(decrypt(blob, &alternate));
        assert_decryption_fails(decrypt(blob, b"unknown-key"));
        assert_authentication_fails(kms.decrypt(&encrypted, b"wrong context"));
        assert_authentication_fails(kms.decrypt(&encrypted, b""));
        let without_aad = kms.encrypt(&key_id, b"without aad", b"").unwrap();
        assert_authentication_fails(kms.decrypt(&without_aad, b"extra aad"));
    }
}

#[test]
fn testDataKeyGenerationWrappingAndUnwrapping() {
    let Some(server) = Server::new() else { return };
    for configuration in Configuration::all() {
        let (key_id, kms) = server.create_kms(configuration);
        for (length, aad) in [
            (16, &b""[..]),
            (16, b"wrapped aad"),
            (32, b""),
            (32, b"wrapped aad"),
            (64, b""),
            (64, b"wrapped aad"),
        ] {
            let generated = kms.generate_data_key(&key_id, length, aad).unwrap();
            let data_key = plaintext(&generated);
            assert_eq!(length, i64::try_from(data_key.len()).unwrap());
            let blob = generated.wrapped.blob.as_bytes();
            assert!(blob.starts_with(&configuration.header()));
            let unwrapped = kms.unwrap_data_key(&generated.wrapped, aad).unwrap();
            assert_eq!(data_key, plaintext(&unwrapped));
            let wrapped = kms.wrap_data_key(&key_id, &data_key, aad).unwrap();
            let unwrapped = kms.unwrap_data_key(&wrapped, aad).unwrap();
            assert_eq!(data_key, plaintext(&unwrapped));
            assert_authentication_fails(kms.unwrap_data_key(&wrapped, b"wrong context"));
        }
        let data_key = random_bytes(32).unwrap();
        let wrapped = kms.encrypt(&key_id, &data_key, b"rewrap").unwrap();
        assert_eq!(data_key, kms.decrypt(&wrapped, b"rewrap").unwrap());
        let unwrapped = kms.unwrap_data_key(&wrapped, b"rewrap").unwrap();
        assert_eq!(data_key, plaintext(&unwrapped));
    }
}

#[test]
fn testEnvelopeEncryption() {
    let Some(server) = Server::new() else { return };
    for configuration in Configuration::all() {
        let (key_id, kms) = server.create_kms(configuration);
        let envelopes = EnvelopeEncrypter::new(Arc::new(kms));
        let plaintext = b"bulk\0payload\xFF".repeat(BULK_PAYLOAD_REPETITIONS);
        let encrypted = envelopes.encrypt(&key_id, &plaintext, b"context").unwrap();
        assert_eq!(
            plaintext,
            envelopes.decrypt(&encrypted, b"context").unwrap()
        );
        assert_decryption_fails(envelopes.decrypt(&encrypted, b"wrong context"));
    }
}

#[test]
fn testUsernameAndPasswordCredentials() {
    let Some(server) = Server::new() else { return };
    for configuration in Configuration::all() {
        let (key_id, _) = server.create_kms(configuration);
        let kms = server.kms_with(configuration, &[], "user:password@");
        let encrypted = kms.encrypt(&key_id, b"credentialed", b"aad").unwrap();
        assert_eq!(b"credentialed", &*kms.decrypt(&encrypted, b"aad").unwrap());
        let blob = encrypted.blob.as_bytes();
        assert!(blob.starts_with(&configuration.header()));
    }
}

#[test]
fn testEncryptedClientPrivateKey() {
    let Some(server) = Server::new() else { return };
    let (Some(key), Some(passphrase)) = (
        Server::file("KMIP_TEST_ENCRYPTED_KEY"),
        Server::file("KMIP_TEST_KEY_PASSPHRASE"),
    ) else {
        return;
    };
    let (key_id, _) = server.create_kms(DEFAULT);
    let kms = |passphrase| {
        let options = [("key", Some(&*key)), ("passphrase", Some(passphrase))];
        server.kms_with(DEFAULT, &options, "")
    };
    let right = kms(&passphrase);
    let encrypted = right.encrypt(&key_id, b"encrypted key", b"").unwrap();
    assert_eq!(b"encrypted key", &*right.decrypt(&encrypted, b"").unwrap());

    let wrong = kms("wrong-private-passphrase");
    let e = assert_throws(RUNTIME, wrong.encrypt(&key_id, b"tls", b""));
    let message = e.message.to_string_lossy();
    assert!(!message.contains("wrong-private-passphrase"));
}

#[test]
fn testAnotherClientIdentityCannotDecrypt() {
    let Some(server) = Server::new() else { return };
    let (Some(certificate), Some(key)) = (
        Server::file("KMIP_TEST_OTHER_CERT"),
        Server::file("KMIP_TEST_OTHER_KEY"),
    ) else {
        return;
    };
    for configuration in Configuration::all() {
        let (key_id, kms) = server.create_kms(configuration);
        let encrypted = kms
            .encrypt(&key_id, b"private plaintext", b"context")
            .unwrap();
        let options = [("cert", Some(&*certificate)), ("key", Some(&*key))];
        let other = server.kms_with(configuration, &options, "");
        let decrypted = kms.decrypt(&encrypted, b"context").unwrap();
        assert_eq!(b"private plaintext", &*decrypted);
        let result = other.decrypt(&encrypted, b"context");
        if is_eviden() {
            assert_decryption_fails(result);
        } else {
            assert_eq!(REASON_PERMISSION_DENIED, failure(result).reason);
        }
    }
}

#[test]
fn testKeyUsageAndLifecycle() {
    let Some(server) = Server::new() else { return };
    for configuration in Configuration::all() {
        let kms = server.kms(configuration);
        let encrypt_only = server.provision_key(configuration, USAGE_ENCRYPT_ONLY, true);
        let restricted = kms.encrypt(&encrypt_only, b"restricted", b"").unwrap();
        let result = kms.decrypt(&restricted, b"");
        if is_eviden() {
            assert_decryption_fails(result);
        } else {
            assert_operational_failure(result);
        }
        let inactive = server.provision_key(configuration, USAGE_ENCRYPT_AND_DECRYPT, false);
        assert_operational_failure(kms.encrypt(&inactive, b"inactive", b""));

        let (key_id, _) = server.create_kms(configuration);
        let revoked = kms.encrypt(&key_id, b"revoked", b"").unwrap();
        server.revoke_key(&key_id);
        assert_operational_failure(kms.encrypt(&key_id, b"after revoke", b""));
        let result = kms.decrypt(&revoked, b"");
        if is_eviden() {
            assert_eq!(b"revoked", &*result.unwrap());
        } else {
            assert_operational_failure(result);
        }
    }
}

#[test]
fn testUnknownKeyIdentifiersAreEscaped() {
    let Some(server) = Server::new() else { return };
    for version in supported_versions() {
        let kms = server.kms(Configuration { version, ..DEFAULT });
        let e = assert_throws(
            KEY_NOT_FOUND,
            kms.encrypt(b"missing\n\x1B[31m", b"data", b""),
        );
        let message = e.message.to_string_lossy();
        assert!(message.contains("\\x0A"));
        assert!(message.contains("\\x1B"));
        assert!(!message.contains('\n'));
    }
}

#[test]
fn testClientWithoutExtendedKeyUsageCannotUseAnotherClientsKey() {
    let Some(server) = Server::new() else { return };
    let (Some(certificate), Some(key)) = (
        Server::file("KMIP_TEST_NO_EKU_CERT"),
        Server::file("KMIP_TEST_NO_EKU_KEY"),
    ) else {
        return;
    };
    let (key_id, owner) = server.create_kms(DEFAULT);
    let encrypted = owner.encrypt(&key_id, b"owner", b"").unwrap();
    assert_eq!(b"owner", &*owner.decrypt(&encrypted, b"").unwrap());
    let options = [("cert", Some(&*certificate)), ("key", Some(&*key))];
    let kms = server.kms_with(DEFAULT, &options, "");
    let result = kms.encrypt(&key_id, b"tls", b"");
    if is_eviden() {
        assert_throws(KEY_NOT_FOUND, result);
    } else {
        assert_eq!(
            OperationFailed::new(REASON_AUTHENTICATION_NOT_SUCCESSFUL, false),
            failure(result)
        );
    }
}

#[test]
fn testTlsVerificationCannotBeBypassed() {
    let Some(server) = Server::new() else { return };
    for change in [
        ("peer_name", Some("wrong.example")),
        // The host does not match the certificate
        ("peer_name", None),
        ("ca", Some(&*server.files[0])),
    ] {
        let kms = server.kms_with(DEFAULT, &[change], "");
        assert_throws_message(
            RUNTIME,
            "Could not establish a verified KMIP TLS connection",
            kms.encrypt(b"key", b"plaintext", b""),
        );
    }
}

#[test]
fn testAnUnconfiguredVendorModeCannotDecryptStoredCiphertext() {
    let Some(server) = Server::new() else { return };
    if !is_eviden() {
        eprintln!("skipped: AES-GCM-SIV requires the Eviden fixture.");
        return;
    }
    let (key_id, kms) = server.create_kms(Configuration {
        cipher: "aes-gcm-siv",
        ..DEFAULT
    });
    let encrypted = kms.encrypt(&key_id, b"plaintext", b"context").unwrap();
    for mode in [None, Some("0x80001234")] {
        let reader = server.kms_with(DEFAULT, &[("mode", mode)], "");
        assert_decryption_fails(reader.decrypt(&encrypted, b"context"));
    }
}

#[test]
fn testVersion21IsRejectedWithoutAffectingVersion20() {
    let Some(server) = Server::new() else { return };
    if is_eviden() {
        eprintln!("skipped: only the PyKMIP fixture is expected to reject KMIP 2.1.");
        return;
    }
    let (key_id, kms) = server.create_kms(DEFAULT);
    let version21 = server.kms(Configuration {
        version: ProtocolVersion::Version21,
        ..DEFAULT
    });
    assert_eq!(
        OperationFailed::new(REASON_INVALID_MESSAGE, false),
        failure(version21.encrypt(&key_id, b"unsupported", b""))
    );
    let encrypted = kms.encrypt(&key_id, b"working", b"").unwrap();
    assert_eq!(b"working", &*kms.decrypt(&encrypted, b"").unwrap());
}
