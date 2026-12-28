//! Port of Symfony\Component\KeyManagement\Bridge\AwsKms\Tests\AwsKmsTest.php.
//!
//! Upstream replaces the methods of the KMS client. Here the client is the
//! real one, over a mock HTTP client that answers as the service does.
//!
//! Upstream: symfony/aws-key-management Tests/AwsKmsTest.php

use std::sync::{Arc, Mutex};

use php2rs_async_aws_core::Configuration;
use php2rs_async_aws_core::credentials::NullProvider;
use php2rs_async_aws_kms::KmsClient;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64};
use php2rs_rustfony_aws_key_management::AwsKms;
use rstest::rstest;
use symfony_http_client::mock_http_client::MockHttpClient;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND, RUNTIME,
};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};

use crate::support::{
    Request, assert_throws, assert_throws_message, cut, mock, never, ok, plaintext, response,
    single,
};

const BASE: &str = "https://example.com";
const ARN: &str = "arn:aws:kms:eu-west-1:111:key/abc";

/// `kmsOverHttp($response)`.
fn over_http(client: Arc<MockHttpClient>) -> AwsKms {
    let mut options = PhpArray::new();
    options.insert("region", Value::from("eu-west-1"));
    let configuration = Configuration::create(&options).unwrap();
    let client = KmsClient::new(
        configuration,
        Some(Box::new(NullProvider)),
        Some(client),
        None,
    );
    AwsKms::new(client.unwrap())
}

/// A client whose every method gives `response`.
fn returning(response: Arc<MockResponse>) -> AwsKms {
    over_http(single(BASE, response))
}

/// The fields of an answer: the bytes are in base64, the key id is not.
fn answer(fields: &[(&str, &[u8])]) -> Arc<MockResponse> {
    let fields: Vec<String> = fields
        .iter()
        .map(|(name, value)| {
            let value = if *name == "KeyId" {
                String::from_utf8(value.to_vec()).unwrap()
            } else {
                base64::encode(value)
            };
            format!("\"{name}\":\"{value}\"")
        })
        .collect();
    ok(format!("{{{}}}", fields.join(",")))
}

/// `makeAwsException($class, $message)`, as the answer of the service.
fn aws_exception(class: &str) -> Arc<MockResponse> {
    response(400, format!("{{\"__type\":\"{class}\"}}"))
}

/// An error of the service without a class of its own.
fn server_error() -> Arc<MockResponse> {
    response(
        500,
        r#"{"__type":"InternalFailure","message":"KMS internal"}"#,
    )
}

fn operation(request: &Request) -> &str {
    let target = request.header("X-Amz-Target");
    let target = target.or_else(|| request.header("x-amz-target"));
    target.unwrap().strip_prefix("TrentService.").unwrap()
}

/// `getPlaintext()` or `getCiphertextBlob()` of the request.
fn bytes(request: &Request, field: &str) -> Vec<u8> {
    base64::decode(request.field(field).unwrap().as_bytes())
}

/// `getEncryptionContext()`.
fn context(request: &Request) -> Option<PhpArray> {
    let json = request.json();
    let context = json.get(&Key::from("EncryptionContext"))?;
    Some(context.as_array().unwrap().clone())
}

/// `['aad' => base64_encode('opaque-aad')]`.
fn opaque_aad() -> PhpArray {
    let mut context = PhpArray::new();
    context.insert("aad", Value::from(base64::encode(b"opaque-aad")));
    context
}

fn ciphertext(blob: &str, key_id: &str) -> Ciphertext {
    Ciphertext::new(blob, key_id)
}

#[test]
fn testEncryptForwardsKeyIdAndPlaintextAndReturnsTheBlobWithTheKeyArn() {
    let (client, requests) = mock(BASE, |_, _| {
        answer(&[
            ("CiphertextBlob", b"binary-blob"),
            ("KeyId", ARN.as_bytes()),
        ])
    });
    let ciphertext = over_http(client).encrypt(b"alias/app-key", b"hello", b"");
    let ciphertext = ciphertext.unwrap();

    let captured = requests.one();
    assert_eq!("Encrypt", operation(&captured));
    assert_eq!(Some("alias/app-key".to_owned()), captured.field("KeyId"));
    assert_eq!(b"hello".to_vec(), bytes(&captured, "Plaintext"));
    assert_eq!(None, context(&captured));
    assert_eq!(ARN.as_bytes(), ciphertext.key_id.as_bytes());
    assert_eq!(b"binary-blob", ciphertext.blob.as_bytes());
}

#[test]
fn testEncryptWithoutKeyIdInTheResponseIsARuntimeException() {
    let kms = returning(answer(&[("CiphertextBlob", b"binary-blob")]));
    assert_throws_message(
        RUNTIME,
        "AWS KMS did not return the ARN of the key it used.",
        kms.encrypt(b"alias/app-key", b"hello", b""),
    );
}

#[test]
fn testEncryptForwardsAadAsBase64EncryptionContextEntry() {
    let (client, requests) = mock(BASE, |_, _| {
        answer(&[("CiphertextBlob", b"blob"), ("KeyId", b"app-key")])
    });
    let kms = over_http(client);
    kms.encrypt(b"app-key", b"hello", b"opaque-aad").unwrap();

    assert_eq!(Some(opaque_aad()), context(&requests.one()));
}

#[test]
fn testEncryptOnNotFoundIsAKeyNotFound() {
    let kms = returning(aws_exception("NotFoundException"));
    let e = assert_throws(KEY_NOT_FOUND, kms.encrypt(b"alias/missing", b"hello", b""));
    assert_eq!(
        "AsyncAws\\Kms\\Exception\\NotFoundException",
        e.previous.unwrap().class
    );
}

#[test]
fn testEncryptWrapsGenericHttpErrorsAsRuntimeException() {
    let kms = returning(server_error());
    assert_throws_message(
        RUNTIME,
        "KMS internal",
        kms.encrypt(b"alias/app-key", b"hello", b""),
    );
}

#[test]
fn testDecryptForwardsKeyIdAndCiphertextAndReturnsPlaintext() {
    let (client, requests) = mock(BASE, |_, _| {
        answer(&[("Plaintext", b"hello"), ("KeyId", ARN.as_bytes())])
    });
    let plaintext = over_http(client).decrypt(&ciphertext("binary-blob", "alias/app-key"), b"");

    let captured = requests.one();
    assert_eq!("Decrypt", operation(&captured));
    assert_eq!(Some("alias/app-key".to_owned()), captured.field("KeyId"));
    assert_eq!(b"binary-blob".to_vec(), bytes(&captured, "CiphertextBlob"));
    assert_eq!(b"hello".to_vec(), plaintext.unwrap());
}

#[test]
fn testDecryptStillAddressesTheKeyThatEncryptedAfterTheAliasIsRetargeted() {
    let alias_target = Arc::new(Mutex::new("arn:aws:kms:eu-west-1:111:key/old"));
    let target = Arc::clone(&alias_target);
    let (client, _) = mock(BASE, move |request, _| {
        let target = *target.lock().unwrap();
        if operation(request) == "Encrypt" {
            let blob = format!("blob-under-{target}");
            return answer(&[
                ("CiphertextBlob", blob.as_bytes()),
                ("KeyId", target.as_bytes()),
            ]);
        }
        let mut key_id = request.field("KeyId").unwrap();
        if key_id == "alias/app-key" {
            target.clone_into(&mut key_id);
        }
        if format!("blob-under-{key_id}").into_bytes() != bytes(request, "CiphertextBlob") {
            return aws_exception("IncorrectKeyException");
        }
        answer(&[("Plaintext", b"hello"), ("KeyId", key_id.as_bytes())])
    });
    let kms = over_http(client);
    let ciphertext = kms.encrypt(b"alias/app-key", b"hello", b"").unwrap();
    *alias_target.lock().unwrap() = "arn:aws:kms:eu-west-1:111:key/new";

    assert_eq!(b"hello".to_vec(), kms.decrypt(&ciphertext, b"").unwrap());
}

#[test]
fn testDecryptOnNotFoundIsMaskedAsDecryptionFailure() {
    let kms = returning(aws_exception("NotFoundException"));
    let result = kms.decrypt(&ciphertext("blob", "alias/missing"), b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testDecryptOnInvalidCiphertextIsADecryptionFailure() {
    let kms = returning(aws_exception("InvalidCiphertextException"));
    let result = kms.decrypt(&ciphertext("tampered", "alias/app-key"), b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testDecryptOnIncorrectKeyIsADecryptionFailure() {
    let kms = returning(aws_exception("IncorrectKeyException"));
    let result = kms.decrypt(&ciphertext("blob-from-other-key", "alias/app-key"), b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testDecryptDoesNotMaskGenericServerErrors() {
    let kms = returning(server_error());
    let result = kms.decrypt(&ciphertext("blob", "alias/app-key"), b"");
    assert_throws_message(RUNTIME, "AWS KMS decrypt failed", result);
}

#[test]
fn testGenerateDataKeyReturnsBothPlaintextAndWrapped() {
    let (client, requests) = mock(BASE, |_, _| {
        answer(&[
            ("CiphertextBlob", b"wrapped-dek"),
            ("Plaintext", &[0xaa; 32]),
            ("KeyId", ARN.as_bytes()),
        ])
    });
    let kms = over_http(client);
    let data_key = kms.generate_data_key(b"alias/app-key", 32, b"").unwrap();

    let captured = requests.one();
    assert_eq!("GenerateDataKey", operation(&captured));
    assert_eq!(Some("alias/app-key".to_owned()), captured.field("KeyId"));
    assert_eq!(
        Some(&Value::Int(32)),
        captured.json().get(&Key::from("NumberOfBytes"))
    );
    assert_eq!(ARN.as_bytes(), data_key.wrapped.key_id.as_bytes());
    assert_eq!(b"wrapped-dek", data_key.wrapped.blob.as_bytes());
    assert_eq!(vec![0xaa; 32], plaintext(&data_key));
}

#[test]
fn testGenerateDataKeyWithoutKeyIdInTheResponseIsARuntimeException() {
    let kms = returning(answer(&[
        ("CiphertextBlob", b"wrapped-dek"),
        ("Plaintext", &[0xaa; 32]),
    ]));
    assert_throws_message(
        RUNTIME,
        "AWS KMS did not return the ARN of the key it used.",
        kms.generate_data_key(b"alias/app-key", 32, b""),
    );
}

#[test]
fn testGenerateDataKeyRejectsTooShortLength() {
    let kms = over_http(never(BASE));
    let result = kms.generate_data_key(b"alias/app-key", 8, b"");
    assert_throws(INVALID_ARGUMENT, result);
}

#[test]
fn testGenerateDataKeyOnNotFoundIsAKeyNotFound() {
    let kms = returning(aws_exception("NotFoundException"));
    let result = kms.generate_data_key(b"alias/missing", 32, b"");
    assert_throws(KEY_NOT_FOUND, result);
}

#[test]
fn testWrapDataKeyRoutesThroughEncrypt() {
    let (client, requests) = mock(BASE, |_, _| {
        answer(&[
            ("CiphertextBlob", b"wrapped-dek"),
            ("KeyId", ARN.as_bytes()),
        ])
    });
    let kms = over_http(client);
    let wrapped = kms.wrap_data_key(b"alias/app-key", &[0xaa; 32], b"opaque-aad");
    let wrapped = wrapped.unwrap();

    let captured = requests.one();
    assert_eq!("Encrypt", operation(&captured));
    assert_eq!(Some("alias/app-key".to_owned()), captured.field("KeyId"));
    assert_eq!(vec![0xaa; 32], bytes(&captured, "Plaintext"));
    assert_eq!(Some(opaque_aad()), context(&captured));
    assert_eq!(ARN.as_bytes(), wrapped.key_id.as_bytes());
    assert_eq!(b"wrapped-dek", wrapped.blob.as_bytes());
}

#[test]
fn testUnwrapDataKeyRoutesThroughDecrypt() {
    let kms = returning(answer(&[
        ("Plaintext", &[0xcc; 32]),
        ("KeyId", b"alias/app-key"),
    ]));
    let data_key = kms.unwrap_data_key(&ciphertext("wrapped-dek", "alias/app-key"), b"");
    let data_key = data_key.unwrap();

    assert_eq!(vec![0xcc; 32], plaintext(&data_key));
    assert_eq!(b"wrapped-dek", data_key.wrapped.blob.as_bytes());
}

#[rstest]
#[case::html("<html>")]
#[case::empty("")]
#[case::text("nope")]
fn testEncryptOnAnUnparsableSuccessBodyIsARuntimeException(#[case] body: &str) {
    let kms = returning(ok(body));
    let result = kms.encrypt(b"alias/app-key", b"hello", b"");
    assert_throws_message(RUNTIME, "AWS KMS encrypt failed", result);
}

#[rstest]
#[case::html("<html>")]
#[case::empty("")]
#[case::text("nope")]
fn testDecryptOnAnUnparsableSuccessBodyIsARuntimeException(#[case] body: &str) {
    let kms = returning(ok(body));
    let result = kms.decrypt(&ciphertext("blob", "alias/app-key"), b"");
    assert_throws_message(RUNTIME, "AWS KMS decrypt failed", result);
}

#[rstest]
#[case::html("<html>")]
#[case::empty("")]
#[case::text("nope")]
fn testGenerateDataKeyOnAnUnparsableSuccessBodyIsARuntimeException(#[case] body: &str) {
    let kms = returning(ok(body));
    let result = kms.generate_data_key(b"alias/app-key", 32, b"");
    assert_throws_message(RUNTIME, "AWS KMS GenerateDataKey failed", result);
}

#[test]
fn testTransportErrorWhileReadingTheBodyIsARuntimeException() {
    let kms = returning(cut(200, r#"{"Plain"#));
    let result = kms.decrypt(&ciphertext("blob", "alias/app-key"), b"");
    assert_throws_message(RUNTIME, "AWS KMS decrypt failed", result);
}

#[test]
fn testTransportErrorWhileReadingAnErrorBodyIsARuntimeException() {
    let kms = returning(cut(500, r#"{"__type"#));
    let result = kms.encrypt(b"alias/app-key", b"hello", b"");
    assert_throws_message(RUNTIME, "AWS KMS encrypt failed", result);
}

/// Not upstream: the request is JSON, which has no bytes that are not
/// UTF-8.
#[test]
fn a_key_id_that_is_not_utf_8_is_refused_as_by_json_encode() {
    let kms = over_http(never(BASE));
    let e = kms.encrypt(b"alias/\xFF", b"hello", b"").unwrap_err();
    assert_eq!("JsonException", e.class);
}
