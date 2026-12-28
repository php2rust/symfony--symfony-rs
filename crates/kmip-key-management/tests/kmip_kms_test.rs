//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Tests\KmipKmsTest.php.
//!
//! A Rust error holds no arguments of the calls, so there is no trace to
//! redact.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Tests/KmipKmsTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Value, serialize};
use php2rs_rustfony_kmip_key_management::kmip::aead::DEFAULT_IV_LENGTH;
use php2rs_rustfony_kmip_key_management::kmip::request_client_interface::{
    AAD, DATA, DECRYPT, ENCRYPT,
};
use php2rs_rustfony_kmip_key_management::kmip::{
    Fields, OperationFailed, RequestClientInterface, ttlv,
};
use php2rs_rustfony_kmip_key_management::{KmipKms, KmipKmsFactory, safe_key_id};
use rstest::rstest;
use symfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND, LOGIC, RUNTIME, UNSUPPORTED_SCHEME, runtime,
};
use symfony_key_management::factory::KmsFactoryInterface as _;
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, Dsn,
    EncrypterInterface as _, KmsInterface as _,
};

use crate::support::{
    assert_throws, assert_throws_message, bytes, client, dsn, hex, key, kmip_dsn, plaintext, tag,
};

const VERSION_MINOR_ITEM_OFFSET: usize = 40;
const INTEGER_ITEM_LENGTH: usize = 16;
const REASON_ITEM_NOT_FOUND: i64 = 0x01;
const REASON_CRYPTOGRAPHIC_FAILURE: i64 = 0x0a;
const REASON_GENERAL_FAILURE: i64 = 0x100;
const AES_GCM_CIPHERTEXT_HEADER: &[u8] = b"\x01\0\0\0\x03\0\0\0\x09";

fn kms_with(client: Arc<dyn RequestClientInterface>, iv_length: i64) -> KmipKms {
    KmipKms::new(client, iv_length, b"aes-gcm", None).unwrap()
}

fn default_kms(client: Arc<dyn RequestClientInterface>) -> KmipKms {
    kms_with(client, DEFAULT_IV_LENGTH)
}

/// A KMS from the DSN with options, whose files do not exist.
fn kms() -> KmipKms {
    KmipKmsFactory
        .create_kms(&dsn(
            "kmip://localhost?cert=/missing/cert&key=/missing/key&version=2.0",
        ))
        .unwrap()
}

/// `self::factory()->create(Dsn::fromString($dsn))`, which must throw.
#[track_caller]
fn assert_invalid_dsn(text: &str) {
    assert_throws(INVALID_ARGUMENT, KmipKmsFactory.create(&dsn(text)));
}

/// The options that every DSN needs.
fn required_options() -> [(&'static str, Value); 3] {
    [
        ("cert", "/missing/cert".into()),
        ("key", "/missing/key".into()),
        ("version", "2.0".into()),
    ]
}

#[track_caller]
fn assert_invalid(message: &str, dsn: &Dsn) {
    assert_throws_message(INVALID_ARGUMENT, message, KmipKmsFactory.create(dsn));
}

#[test]
fn testInjectedClientDoesNotRequireConnectionSettings() {
    let kms = default_kms(client(|_, _| Err(runtime("Test client was called."))));
    assert_eq!(KmipKms::CLASS, kms.class());
    assert_throws_message(
        RUNTIME,
        "Test client was called.",
        kms.encrypt(b"key", b"plaintext", b""),
    );
}

#[test]
fn testOversizedStoredCiphertextIsRejectedAsInvalidCiphertext() {
    let kms = default_kms(client(|_, _| {
        panic!("An oversized ciphertext must not reach the server.")
    }));
    let blob = [
        AES_GCM_CIPHERTEXT_HEADER,
        b"\x10",
        &[b'i'; 16],
        &[b't'; 16],
        &vec![b'x'; ttlv::MAX_FRAME],
    ];
    let ciphertext = Ciphertext::new(blob.concat(), "key");
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b""));
}

#[test]
fn testFactoryRequiresCertificateAndKeyBeforeConnection() {
    assert_invalid_dsn("kmip://localhost?cert=/tmp/client.crt&version=2.0");
}

#[test]
fn testInvalidCiphertextIsRejectedBeforeOpeningAConnection() {
    let blob = [AES_GCM_CIPHERTEXT_HEADER, b"short"].concat();
    assert_throws(
        DECRYPTION_FAILED,
        kms().decrypt(&Ciphertext::new(blob, "key"), b""),
    );
}

#[rstest]
#[case::invalid_authentication_tag(REASON_CRYPTOGRAPHIC_FAILURE, DECRYPTION_FAILED, true)]
#[case::missing_key(REASON_ITEM_NOT_FOUND, DECRYPTION_FAILED, true)]
#[case::server_failure(REASON_GENERAL_FAILURE, OperationFailed::CLASS, true)]
#[case::outer_failure_with_no_operation(REASON_ITEM_NOT_FOUND, OperationFailed::CLASS, false)]
fn testDecryptDistinguishesCiphertextFailuresFromServerFailures(
    #[case] reason: i64,
    #[case] class: &str,
    #[case] has_operation: bool,
) {
    let kms = default_kms(client(move |_, _| {
        Err(OperationFailed::new(reason, has_operation).into_thrown())
    }));
    let blob = [
        AES_GCM_CIPHERTEXT_HEADER,
        b"\x10",
        &[b'i'; 16],
        &[b't'; 16],
        b"encrypted",
    ];
    let e = assert_throws(
        RUNTIME,
        kms.decrypt(&Ciphertext::new(blob.concat(), "key"), b""),
    );
    assert_eq!(class, e.class);
}

#[rstest]
#[case::missing_key(REASON_ITEM_NOT_FOUND, true, KEY_NOT_FOUND)]
#[case::server_failure(REASON_GENERAL_FAILURE, true, OperationFailed::CLASS)]
#[case::outer_missing_key_failure(REASON_ITEM_NOT_FOUND, false, OperationFailed::CLASS)]
fn testEncryptMapsOnlyOperationLevelMissingKeys(
    #[case] reason: i64,
    #[case] has_operation: bool,
    #[case] class: &str,
) {
    let kms = default_kms(client(move |_, _| {
        Err(OperationFailed::new(reason, has_operation).into_thrown())
    }));
    let e = assert_throws(RUNTIME, kms.encrypt(b"key", b"plaintext", b""));
    assert_eq!(class, e.class);
}

type Requests = Arc<Mutex<Vec<(i64, Fields)>>>;

/// A client that keeps the requests. It encrypts to as many letters `e` and
/// decrypts to the first plaintext.
fn recording_client() -> (Arc<dyn RequestClientInterface>, Requests) {
    let requests = Requests::default();
    let kept = Arc::clone(&requests);
    let client = client(move |operation, fields| {
        let mut requests = kept.lock().unwrap();
        requests.push((operation, fields.clone()));
        let first = &requests[0].1[&DATA].value;
        Ok(if operation == ENCRYPT {
            let encrypted = "e".repeat(fields[&DATA].value.len());
            vec![key("key"), bytes(DATA, encrypted), tag()]
        } else {
            vec![key("key"), bytes(DATA, &**first)]
        })
    });
    (client, requests)
}

/// The operations and their additional data.
fn associated_data(requests: &Requests) -> Vec<(i64, Vec<u8>)> {
    let requests = requests.lock().unwrap();
    requests
        .iter()
        .map(|(operation, fields)| (*operation, fields[&AAD].value.clone()))
        .collect()
}

fn header(rest: &str) -> Vec<u8> {
    [AES_GCM_CIPHERTEXT_HEADER, b"\x0C", rest.as_bytes()].concat()
}

#[test]
fn testInjectedClientReceivesAuthenticatedHeaderAndIvLengthSurvivesConfigurationChange() {
    let (client, requests) = recording_client();
    let short = kms_with(Arc::clone(&client), 12);
    let long = kms_with(client, 16);
    let ciphertext = short.encrypt(b"key", b"plaintext", b"aad").unwrap();
    assert!(ciphertext.blob.as_bytes().starts_with(&header("")));
    assert_eq!(b"plaintext", &*long.decrypt(&ciphertext, b"aad").unwrap());
    assert_eq!(
        vec![(ENCRYPT, header("aad")), (DECRYPT, header("aad"))],
        associated_data(&requests)
    );
}

#[test]
fn testDataKeyGenerationAndUnwrapUseTheSameAuthenticatedDataWithoutAServer() {
    let (client, requests) = recording_client();
    let kms = default_kms(client);
    let generated = kms.generate_data_key(b"key", 32, b"context").unwrap();
    let blob = generated.wrapped.blob.as_bytes();
    assert!(blob.starts_with(AES_GCM_CIPHERTEXT_HEADER));
    let data_key = plaintext(&generated);
    assert_eq!(32, data_key.len());
    let unwrapped = kms.unwrap_data_key(&generated.wrapped, b"context").unwrap();
    assert_eq!(data_key, plaintext(&unwrapped));
    assert_eq!(
        vec![(ENCRYPT, header("context")), (DECRYPT, header("context"))],
        associated_data(&requests)
    );
}

#[test]
fn testWrapDataKeyEncryptsTheKeyUnderTheSameAuthenticatedData() {
    let (client, requests) = recording_client();
    let wrapped = default_kms(client)
        .wrap_data_key(b"key", &[0xaa; 32], b"context")
        .unwrap();
    assert!(wrapped.blob.as_bytes().starts_with(&header("")));
    assert_eq!(
        vec![(ENCRYPT, header("context"))],
        associated_data(&requests)
    );
    assert_eq!([0xaa; 32], *requests.lock().unwrap()[0].1[&DATA].value);
}

#[test]
fn testFactorySetsTheIvLength() {
    for (option, iv_length) in [("", 12), ("&iv_length=12", 12), ("&iv_length=16", 16)] {
        let dsn = dsn(&format!(
            "kmip://localhost?cert=a&key=b&version=2.0{option}"
        ));
        let kms = KmipKmsFactory.create_kms(&dsn).unwrap();
        assert_eq!(iv_length, kms.cipher().iv_length());
    }
}

#[rstest]
#[case::too_short("kmip://localhost?cert=a&key=b&version=2.0&iv_length=11")]
#[case::too_long("kmip://localhost?cert=a&key=b&version=2.0&iv_length=256")]
#[case::not_an_integer("kmip://localhost?cert=a&key=b&version=2.0&iv_length=12.5")]
fn testFactoryRejectsInvalidAesGcmIvLengthOptions(#[case] dsn: &str) {
    assert_invalid_dsn(dsn);
}

#[test]
fn testFactoryRejectsNonStringIvLength() {
    let [cert, private_key, version] = required_options();
    assert_invalid(
        "The \"iv_length\" option of the \"kmip://\" DSN must be a string.",
        &kmip_dsn(
            "localhost",
            [cert, private_key, version, ("iv_length", 12.into())],
        ),
    );
}

#[rstest]
#[case::empty(&[], b"key")]
#[case::short(&[AES_GCM_CIPHERTEXT_HEADER, b"\x0C", &[0; 27]], b"key")]
#[case::unknown_format(
    &[b"\x02", &AES_GCM_CIPHERTEXT_HEADER[1..], b"\x0C", &[0; 28]],
    b"key"
)]
#[case::invalid_key_id(&[AES_GCM_CIPHERTEXT_HEADER, b"\x0C", &[0; 28]], b"\xFF")]
fn testMalformedCiphertextIsRejectedBeforeConnection(
    #[case] blob: &[&[u8]],
    #[case] key_id: &[u8],
) {
    let ciphertext = Ciphertext::new(blob.concat(), key_id);
    assert_throws(DECRYPTION_FAILED, kms().decrypt(&ciphertext, b""));
}

#[test]
fn testInvalidKeyIdIsRejectedBeforeOpeningAConnection() {
    assert_throws(INVALID_ARGUMENT, kms().encrypt(b"\xFF", b"plaintext", b""));
}

#[rstest]
#[case::empty(vec![])]
#[case::invalid_utf8(vec![0xFF])]
#[case::too_long_for_frame(vec![b'a'; ttlv::MAX_FRAME])]
fn testInvalidKeyIdVariantsAreRejectedBeforeConnection(#[case] key_id: Vec<u8>) {
    assert_throws(INVALID_ARGUMENT, kms().encrypt(&key_id, b"plaintext", b""));
}

#[test]
fn testDataKeyBelowMinimumIsRejectedBeforeConnection() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "The KMIP data key length must be at least 16 bytes and fit in one frame.",
        kms().generate_data_key(b"key", 15, b""),
    );
}

#[test]
fn testDisplayedKeyIdEscapesUtf8ControlCharacters() {
    assert_eq!("missing\\xC29B[31m", safe_key_id("missing\u{9B}[31m"));
    assert_eq!("missing\\xE280AEevil", safe_key_id("missing\u{202E}evil"));
}

#[test]
fn testSecretHoldersAreNotDumpableOrSerializable() {
    let kms = KmipKmsFactory
        .create_kms(&dsn(
            "kmip://user:header-secret@localhost?cert=/missing/cert&key=/missing/key\
             &version=2.0&passphrase=private-secret",
        ))
        .unwrap();
    let dump = format!("{kms:?}");
    assert!(!dump.contains("private-secret"));
    assert!(!dump.contains("header-secret"));
    let serialized = serialize::try_serialize(&Value::new_object(kms));
    assert_throws(LOGIC, serialized);
}

#[test]
fn testFactoryAcceptsAnUnopenedClientAndParsedCredentials() {
    for text in [
        "kmip://u:p@localhost?cert=/missing/cert&key=/missing/key&version=1.4",
        "kmip://:@localhost?cert=/missing/cert&key=/missing/key&version=2.0",
    ] {
        let kms = KmipKmsFactory.create(&dsn(text)).unwrap();
        assert_eq!(KmipKms::CLASS, kms.class());
    }
}

#[test]
fn testFactorySelectsVersion21WithoutOpeningAConnection() {
    let client = KmipKmsFactory
        .create_protocol_client(&dsn(
            "kmip://localhost?cert=/missing/cert&key=/missing/key&version=2.1",
        ))
        .unwrap();
    let request = client.build_request(ENCRYPT, b"").unwrap();
    assert_eq!(
        "42006a0200000004000000020000000042006b02000000040000000100000000",
        hex(&request[24..56])
    );
}

#[test]
fn testInvalidVersionMessageListsEverySupportedVersion() {
    let e = assert_throws(
        INVALID_ARGUMENT,
        KmipKmsFactory.create(&dsn("kmip://localhost?cert=a&key=b&version=unsupported")),
    );
    assert_eq!(
        "Supported KMIP versions are 1.4, 2.0 and 2.1.",
        e.message.to_string_lossy()
    );
}

#[test]
fn testFactorySupportsOnlyKmip() {
    assert!(KmipKmsFactory.supports(&dsn("kmip://localhost?cert=a&key=b")));
    let foreign = dsn("sodium://localhost");
    assert!(!KmipKmsFactory.supports(&foreign));
    assert_throws(UNSUPPORTED_SCHEME, KmipKmsFactory.create(&foreign));
}

#[test]
fn testFactoryUsesExplicitVersionAndEmptyUserinfoOmitsAuthentication() {
    for text in [
        "kmip://localhost?cert=a&key=b&version=2.0",
        "kmip://:@localhost?cert=a&key=b&version=2.0",
    ] {
        let protocol = KmipKmsFactory.create_protocol_client(&dsn(text)).unwrap();
        let frame = protocol.build_request(ENCRYPT, b"").unwrap();
        let minor = &frame[VERSION_MINOR_ITEM_OFFSET..][..INTEGER_ITEM_LENGTH];
        assert_eq!("42006b02000000040000000000000000", hex(minor));
        assert!(!hex(&frame).contains("42000c01"));
    }
}

#[test]
fn testFactoryRequiresVersion() {
    assert_invalid(
        "The \"kmip://\" DSN requires a \"version\" option.",
        &dsn("kmip://localhost?cert=a&key=b"),
    );
}

#[test]
fn testFactoryAcceptsBracketedIpv6Host() {
    let dsn = dsn("kmip://[::1]:5696?cert=/missing/cert&key=/missing/key&version=2.0");
    assert_eq!(KmipKms::CLASS, KmipKmsFactory.create(&dsn).unwrap().class());
}

#[rstest]
#[case::invalid_address("[invalid]")]
#[case::missing_closing_bracket("[::1")]
fn testFactoryRejectsInvalidBracketedIpv6Host(#[case] host: &str) {
    let [cert, private_key, _] = required_options();
    assert_invalid(
        "The KMIP host is invalid.",
        &kmip_dsn(host, [cert, private_key]),
    );
}

#[test]
fn testFactoryRejectsNonStringOptionalValue() {
    let [cert, private_key, version] = required_options();
    assert_invalid(
        "The \"timeout\" option of the \"kmip://\" DSN must be a string.",
        &kmip_dsn(
            "localhost",
            [cert, private_key, version, ("timeout", 10.into())],
        ),
    );
}

#[test]
fn testFactoryRejectsNonStringVersion() {
    let [cert, private_key, _] = required_options();
    assert_invalid(
        "The \"version\" option of the \"kmip://\" DSN must be a string.",
        &kmip_dsn("localhost", [cert, private_key, ("version", 2.into())]),
    );
}

#[rstest]
#[case::zero(0)]
#[case::above_65535(65536)]
fn testFactoryRejectsAnInvalidPort(#[case] port: i64) {
    let dsn = Dsn {
        port: Some(port),
        ..kmip_dsn("localhost", required_options())
    };
    assert_invalid("The KMIP port must be between 1 and 65535.", &dsn);
}

#[rstest]
#[case::slash("bad/host")]
#[case::whitespace("bad host")]
fn testFactoryRejectsAnInvalidHost(#[case] host: &str) {
    assert_invalid(
        "The KMIP host is invalid.",
        &kmip_dsn(host, required_options()),
    );
}

#[test]
fn testFactoryRejectsInvalidCredentialEncoding() {
    let dsn = Dsn {
        user: Some("user".into()),
        password: Some(b"\xFF"[..].into()),
        ..kmip_dsn("localhost", required_options())
    };
    assert_throws(INVALID_ARGUMENT, KmipKmsFactory.create(&dsn));
}

#[test]
fn testFactoryRejectsHalfParsedCredentials() {
    assert_invalid_dsn("kmip://u:@localhost?cert=/missing/cert&key=/missing/key&version=2.0");
}

#[rstest]
#[case::no_host("kmip://?cert=a&key=b&version=2.0")]
#[case::path("kmip://localhost/path?cert=a&key=b&version=2.0")]
#[case::no_cert("kmip://localhost?key=b&version=2.0")]
#[case::no_key("kmip://localhost?cert=a&version=2.0")]
#[case::empty_cert("kmip://localhost?cert=&key=b&version=2.0")]
#[case::unknown_option("kmip://localhost?cert=a&key=b&version=2.0&verify=false")]
#[case::forbidden_peer_override("kmip://localhost?cert=a&key=b&version=2.0&verify_peer=0")]
#[case::nonscalar_option("kmip://localhost?cert=a&key=b&version=2.0&ca[]=x")]
#[case::nonscalar_cert("kmip://localhost?cert[]=x&key=b&version=2.0")]
#[case::invalid_version("kmip://localhost?cert=a&key=b&version=3.0")]
#[case::version_1_0("kmip://localhost?cert=a&key=b&version=1.0")]
#[case::version_1_1("kmip://localhost?cert=a&key=b&version=1.1")]
#[case::version_1_2("kmip://localhost?cert=a&key=b&version=1.2")]
#[case::version_1_3("kmip://localhost?cert=a&key=b&version=1.3")]
#[case::future_version("kmip://localhost?cert=a&key=b&version=2.2")]
#[case::incomplete_version("kmip://localhost?cert=a&key=b&version=2")]
#[case::empty_version("kmip://localhost?cert=a&key=b&version=")]
#[case::empty_peer_name("kmip://localhost?cert=a&key=b&version=2.0&peer_name=")]
#[case::empty_certificate_authority("kmip://localhost?cert=a&key=b&version=2.0&ca=")]
#[case::unknown_cipher("kmip://localhost?cert=a&key=b&version=2.0&cipher=unknown")]
#[case::zero_timeout("kmip://localhost?cert=a&key=b&version=2.0&timeout=0")]
#[case::invalid_timeout("kmip://localhost?cert=a&key=b&version=2.0&timeout=nan")]
#[case::password_without_user("kmip://:pass@localhost?cert=a&key=b&version=2.0")]
#[case::user_without_password("kmip://user@localhost?cert=a&key=b&version=2.0")]
fn testFactoryRejectsInvalidDsnBeforeOpeningAConnection(#[case] dsn: &str) {
    assert_invalid_dsn(dsn);
}

#[test]
fn testCertificateReadabilityIsCheckedAtConnectionTime() {
    let e = assert_throws(INVALID_ARGUMENT, kms().encrypt(b"key", b"plaintext", b""));
    let message = e.message.to_string_lossy();
    assert!(message.contains("cert"));
    assert!(!message.contains("/missing"));
}
