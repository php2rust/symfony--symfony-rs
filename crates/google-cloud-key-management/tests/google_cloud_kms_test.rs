//! Port of Symfony\Component\KeyManagement\Bridge\GoogleCloudKms\Tests\GoogleCloudKmsTest.php.
//!
//! Upstream: symfony/google-cloud-key-management Tests/GoogleCloudKmsTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64};
use php2rs_rustfony_google_cloud_key_management::{
    GoogleCloudKms, ServiceAccountTokenProvider, TokenProviderInterface,
};
use rstest::rstest;
use symfony_http_client::{HttpClientInterface as _, MockHttpClient, MockResponse};
use symfony_key_management::exception::{
    DECRYPTION_FAILED, INVALID_ARGUMENT, KEY_NOT_FOUND, RUNTIME, is_a, runtime,
};
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};

use crate::service_account_token_provider_test::PRIVATE_KEY;
use crate::support::{
    Request, StaticToken, Tokens, assert_throws, assert_throws_message, counting_cancels, cut,
    decoded, mock, never, ok, plaintext, redirection, response, single, transport_exception,
    unbuffered,
};

pub const BASE: &str = "https://cloudkms.googleapis.com/v1/";
pub const KEY: &str = "projects/my-proj/locations/global/keyRings/app/cryptoKeys/master";
const AAD: &[u8] = b"tenant=acme";

fn kms(client: Arc<MockHttpClient>) -> GoogleCloudKms {
    GoogleCloudKms::new(client, Arc::new(StaticToken("T")))
}

/// `base_convert(hash('crc32c', $bytes), 16, 10)`.
fn crc32c(bytes: &[u8]) -> String {
    let checksum = bytes.iter().fold(u32::MAX, |checksum, byte| {
        (0..8).fold(checksum ^ u32::from(*byte), |checksum, _| {
            (checksum >> 1) ^ (0x82f6_3b78 * (checksum & 1))
        })
    });
    (!checksum).to_string()
}

/// `encryptedResponse($ciphertext, $version)`.
fn encrypted_with(ciphertext: &str, version: &str) -> Arc<MockResponse> {
    let checksum = crc32c(&base64::decode_strict(ciphertext.as_bytes()).unwrap());
    ok(format!(
        r#"{{"name":"{KEY}/cryptoKeyVersions/{version}","ciphertext":"{ciphertext}","ciphertextCrc32c":"{checksum}","verifiedPlaintextCrc32c":true,"verifiedAdditionalAuthenticatedDataCrc32c":true}}"#
    ))
}

pub fn encrypted_response(ciphertext: &str) -> Arc<MockResponse> {
    encrypted_with(ciphertext, "1")
}

/// `decryptedResponse($plaintext)`.
fn opened(plaintext: &[u8]) -> Arc<MockResponse> {
    ok(format!(
        r#"{{"plaintext":"{}","plaintextCrc32c":"{}"}}"#,
        base64::encode(plaintext),
        crc32c(plaintext)
    ))
}

/// `['error' => ['message' => $message]]`.
fn refused(status: i64, message: &str) -> Arc<MockResponse> {
    response(status, format!(r#"{{"error":{{"message":"{message}"}}}}"#))
}

#[test]
fn testEncryptSendsBase64PlaintextAndReturnsCloudKmsCiphertext() {
    let (client, requests) = mock(BASE, |_, _| encrypted_response("Y2lwaGVyRnJvbUdjcA=="));
    let kms = GoogleCloudKms::new(client, Arc::new(StaticToken("TOKEN")));
    let ciphertext = kms.encrypt(KEY.as_bytes(), b"hello", b"").unwrap();
    assert_eq!(Ciphertext::new("Y2lwaGVyRnJvbUdjcA==", KEY), ciphertext);

    let request = requests.one();
    assert_eq!("POST", request.method);
    assert_eq!(format!("{BASE}{KEY}:encrypt"), request.url);
    assert_eq!(Some("aGVsbG8="), request.field("plaintext").as_deref());
    assert_eq!(Some("Bearer TOKEN"), request.header("Authorization"));
}

/// `mockClient($kmsResponses, $issuedTokens, …)`: Cloud KMS and the token
/// endpoint.
/// The requests of both are recorded apart.
struct Google {
    client: Arc<MockHttpClient>,
    token_requests: Arc<Mutex<usize>>,
    kms_requests: Arc<Mutex<Vec<Request>>>,
}

fn issued(token: &str) -> Arc<MockResponse> {
    ok(format!(r#"{{"access_token":"{token}","expires_in":3600}}"#))
}

fn google(kms_responses: Vec<Arc<MockResponse>>, tokens: Vec<Arc<MockResponse>>) -> Google {
    let kms_responses = Mutex::new(kms_responses.into_iter());
    let tokens = Mutex::new(tokens.into_iter());
    let token_requests = Arc::new(Mutex::new(0));
    let kms_requests = Arc::new(Mutex::new(Vec::new()));
    let (count, log) = (Arc::clone(&token_requests), Arc::clone(&kms_requests));
    let (client, _) = mock(BASE, move |request, _| {
        if request.url == "https://oauth2.googleapis.com/token" {
            *count.lock().unwrap() += 1;
            let next = tokens.lock().unwrap().next();
            return next.unwrap_or_else(|| panic!("Unexpected token request."));
        }
        log.lock().unwrap().push(request.clone());
        let next = kms_responses.lock().unwrap().next();
        next.unwrap_or_else(|| panic!("Unexpected KMS request."))
    });
    Google {
        client,
        token_requests,
        kms_requests,
    }
}

/// A KMS with the tokens of Google.
fn kms_of(client: &Arc<MockHttpClient>) -> GoogleCloudKms {
    let client = Arc::clone(client);
    let tokens = ServiceAccountTokenProvider::new(
        Arc::clone(&client) as _,
        "sa@my-proj.iam.gserviceaccount.com",
        PRIVATE_KEY,
    );
    GoogleCloudKms::new(client, Arc::new(tokens))
}

impl Google {
    fn new(kms_responses: Vec<Arc<MockResponse>>, tokens: &[&str]) -> Self {
        google(
            kms_responses,
            tokens.iter().map(|token| issued(token)).collect(),
        )
    }

    /// The KMS, with the tokens of Google.
    fn kms(&self) -> GoogleCloudKms {
        kms_of(&self.client)
    }

    #[track_caller]
    fn assert_counts(&self, token_requests: usize, kms_requests: usize) {
        assert_eq!(token_requests, *self.token_requests.lock().unwrap());
        assert_eq!(kms_requests, self.kms_requests.lock().unwrap().len());
    }

    /// The tokens of the requests to the KMS.
    fn tokens(&self) -> Vec<String> {
        let requests = self.kms_requests.lock().unwrap();
        let token = |request: &Request| {
            let header = request.header("Authorization").unwrap();
            header.strip_prefix("Bearer ").unwrap().to_owned()
        };
        requests.iter().map(token).collect()
    }
}

fn success() -> Arc<MockResponse> {
    encrypted_response("ciphertext")
}

#[test]
fn testRejectedCachedTokenIsRefreshedAndRetried() {
    let answers = vec![
        success(),
        refused(401, "expired token"),
        success(),
        success(),
    ];
    let google = Google::new(answers, &["T1", "T2"]);
    let kms = google.kms();
    for plaintext in ["first", "second", "third"] {
        kms.encrypt(KEY.as_bytes(), plaintext.as_bytes(), b"")
            .unwrap();
    }
    google.assert_counts(2, 4);
    assert_eq!(vec!["T1", "T1", "T2", "T2"], google.tokens());
}

#[test]
fn testInitialTokenTransportFailureIsWrapped() {
    let error = transport_exception("Token endpoint unavailable.");
    let tokens = Tokens::new(vec![Err(error.clone())]);
    let result = GoogleCloudKms::new(never(BASE), tokens).encrypt(KEY.as_bytes(), b"hello", b"");
    let e = assert_throws(RUNTIME, result);
    assert_eq!(
        PhpString::from("Failed to reach Google Cloud KMS."),
        e.message
    );
    assert_eq!(error.message, e.previous.unwrap().message);
}

#[test]
fn testSecondUnauthorizedResponseInvalidatesTheReplacementToken() {
    let answers = vec![
        refused(401, "expired"),
        refused(401, "replacement rejected"),
        success(),
    ];
    let google = Google::new(answers, &["T1", "T2", "T3"]);
    let kms = google.kms();
    let result = kms.encrypt(KEY.as_bytes(), b"first", b"");
    assert_throws_message(RUNTIME, "(HTTP 401): \"replacement rejected\"", result);
    google.assert_counts(2, 2);

    kms.encrypt(KEY.as_bytes(), b"second", b"").unwrap();
    google.assert_counts(3, 3);
    assert_eq!("T3", google.tokens()[2]);
}

#[test]
fn testForbiddenResponseAfterRetryKeepsTheReplacementToken() {
    let answers = vec![
        refused(401, "expired"),
        refused(403, "permission denied"),
        refused(403, "permission denied"),
    ];
    let google = Google::new(answers, &["T1", "T2"]);
    let kms = google.kms();
    let message = "(HTTP 403): \"permission denied\"";
    let result = kms.encrypt(KEY.as_bytes(), b"first", b"");
    assert_throws_message(RUNTIME, message, result);
    google.assert_counts(2, 2);

    let result = kms.encrypt(KEY.as_bytes(), b"second", b"");
    assert_throws_message(RUNTIME, message, result);
    google.assert_counts(2, 3);
    assert_eq!("T2", google.tokens()[2]);
}

#[rstest]
#[case::forbidden(403)]
#[case::throttled(429)]
#[case::server_error(500)]
fn testOtherHttpErrorsKeepTheCachedToken(#[case] status: i64) {
    let answers = vec![refused(status, "request denied"), success()];
    let google = Google::new(answers, &["T1"]);
    let kms = google.kms();
    let result = kms.encrypt(KEY.as_bytes(), b"first", b"");
    let message = format!("(HTTP {status}): \"request denied\"");
    assert_throws_message(RUNTIME, &message, result);
    google.assert_counts(1, 1);

    kms.encrypt(KEY.as_bytes(), b"second", b"").unwrap();
    google.assert_counts(1, 2);
    assert_eq!("T1", google.tokens()[1]);
}

#[test]
fn testReacquiringTheSameRejectedTokenLeavesItUncached() {
    let answers = vec![refused(401, "expired"), success()];
    let google = Google::new(answers, &["T1", "T1", "T2"]);
    let kms = google.kms();
    let result = kms.encrypt(KEY.as_bytes(), b"first", b"");
    assert_throws_message(RUNTIME, "(HTTP 401): \"expired\"", result);
    google.assert_counts(2, 1);

    kms.encrypt(KEY.as_bytes(), b"second", b"").unwrap();
    google.assert_counts(3, 2);
    assert_eq!("T2", google.tokens()[1]);
}

#[test]
fn testGenerateDataKeyRetryReusesTheSamePlaintext() {
    let answers = vec![refused(401, "expired"), encrypted_response("wrapped")];
    let google = Google::new(answers, &["T1", "T2"]);
    let (client, canceled) = counting_cancels(&google.client);
    let data_key = kms_of(&client)
        .generate_data_key(KEY.as_bytes(), 32, b"")
        .unwrap();
    google.assert_counts(2, 2);
    assert_eq!(vec!["T1", "T2"], google.tokens());
    assert_eq!(1, *canceled.lock().unwrap());

    let requests = google.kms_requests.lock().unwrap();
    assert_eq!("POST", requests[0].method);
    assert_eq!("POST", requests[1].method);
    assert_eq!(requests[0].url, requests[1].url);
    assert_eq!(requests[0].body, requests[1].body);
    assert_eq!(
        Some(base64::encode(&plaintext(&data_key))),
        requests[0].field("plaintext")
    );
    assert_eq!(format!("{BASE}{KEY}:encrypt"), requests[1].url);
}

#[test]
fn testTokenAcquisitionFailureAfterUnauthorizedResponseIsReported() {
    let failure = response(503, r#"{"error":"invalid_client"}"#);
    let google = google(vec![refused(401, "expired")], vec![issued("T1"), failure]);
    let result = google.kms().encrypt(KEY.as_bytes(), b"hello", b"");
    let message = "Google token request failed (HTTP 503)";
    assert_throws_message(RUNTIME, message, result);
    google.assert_counts(2, 1);
}

/// The answer to an encryption whose second token request fails.
fn refresh_failure(
    error: php2rs_compatibility_tools::value::Thrown,
) -> php2rs_compatibility_tools::value::Thrown {
    let google = Google::new(vec![refused(401, "expired")], &[]);
    let (client, canceled) = counting_cancels(&google.client);
    let tokens: Arc<dyn TokenProviderInterface> =
        Tokens::new(vec![Ok(PhpString::from("T1")), Err(error)]);
    let result = GoogleCloudKms::new(client, tokens).encrypt(KEY.as_bytes(), b"hello", b"");
    google.assert_counts(0, 1);
    assert_eq!(1, *canceled.lock().unwrap());
    assert_throws(RUNTIME, result)
}

#[test]
fn testRefreshFailurePropagatesTheOriginalExceptionAndCancelsTheResponse() {
    let error = runtime("Refresh failed.");
    let caught = refresh_failure(error.clone());
    assert_eq!(error.message, caught.message);
    assert_eq!(None, caught.previous);
}

#[test]
fn testReplacementTokenTransportFailureIsWrappedAndCancelsTheResponse() {
    let error = transport_exception("Token endpoint unavailable.");
    let caught = refresh_failure(error.clone());
    assert_eq!(
        PhpString::from("Failed to reach Google Cloud KMS."),
        caught.message
    );
    assert_eq!(error.message, caught.previous.unwrap().message);
}

fn from_gcp() -> Ciphertext {
    Ciphertext::new("Y2lwaGVyRnJvbUdjcA==", KEY)
}

#[test]
fn testDecryptAfterTokenRefreshStillMasksClientErrors() {
    let answers = vec![refused(401, "expired"), refused(404, "invalid ciphertext")];
    let google = Google::new(answers, &["T1", "T2"]);
    let result = google.kms().decrypt(&from_gcp(), b"");
    assert_throws(DECRYPTION_FAILED, result);
    google.assert_counts(2, 2);
    assert_eq!(vec!["T1", "T2"], google.tokens());
}

#[test]
fn testDecryptAfterRepeatedUnauthorizedResponsesReportsAuthenticationFailure() {
    let answers = vec![
        refused(401, "expired"),
        refused(401, "replacement rejected"),
    ];
    let google = Google::new(answers, &["T1", "T2"]);
    let result = google.kms().decrypt(&from_gcp(), b"");
    let message = "(HTTP 401): \"replacement rejected\"";
    let e = assert_throws_message(RUNTIME, message, result);
    assert!(!is_a(&e, DECRYPTION_FAILED));
    google.assert_counts(2, 2);
}

#[test]
fn testEncryptForwardsAadAsBase64Bytes() {
    let (client, requests) = mock(BASE, |_, _| encrypted_response("ct"));
    kms(client).encrypt(KEY.as_bytes(), b"hello", AAD).unwrap();
    assert_eq!(
        Some(base64::encode(AAD)),
        requests.one().field("additionalAuthenticatedData")
    );
}

#[test]
fn testDecryptDecodesPlaintext() {
    let plaintext = kms(single(BASE, opened(b"hello"))).decrypt(&from_gcp(), b"");
    assert_eq!(b"hello", &*plaintext.unwrap());
}

#[test]
fn testDecryptStripsCryptoKeyVersionFromTheKeyId() {
    let (client, requests) = mock(BASE, |_, _| opened(b"hello"));
    let key_id = format!("{KEY}/cryptoKeyVersions/3");
    let ciphertext = Ciphertext::new("Y2lwaGVyRnJvbUdjcA==", key_id);
    kms(client).decrypt(&ciphertext, b"").unwrap();
    assert_eq!(format!("{BASE}{KEY}:decrypt"), requests.one().url);
}

#[test]
fn testDecryptOnHttp400IsADecryptionFailure() {
    let body = r#"{"error":{"code":400,"status":"INVALID_ARGUMENT","message":"invalid"}}"#;
    let ciphertext = Ciphertext::new("tampered", KEY);
    let result = kms(single(BASE, response(400, body))).decrypt(&ciphertext, b"");
    assert_throws(DECRYPTION_FAILED, result);
}

const NO_SUCH_KEY: &str = r#"{"error":{"status":"NOT_FOUND","message":"no such key"}}"#;

#[test]
fn testDecryptOnHttp404IsAlsoADecryptionFailure() {
    let ciphertext = Ciphertext::new("whatever", KEY);
    let result = kms(single(BASE, response(404, NO_SUCH_KEY))).decrypt(&ciphertext, b"");
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testEncryptOnHttp404IsKeyNotFound() {
    let kms = kms(single(BASE, response(404, NO_SUCH_KEY)));
    let result = kms.encrypt(KEY.as_bytes(), b"hello", b"");
    assert_throws(KEY_NOT_FOUND, result);
}

/// The exception of an encryption that gets `answer`.
#[track_caller]
fn encryption_error(message: &str, answer: Arc<MockResponse>) -> String {
    let result = kms(single(BASE, answer)).encrypt(KEY.as_bytes(), b"hello", b"");
    let e = assert_throws_message(RUNTIME, message, result);
    e.message.to_string_lossy().into_owned()
}

#[test]
fn testServerErrorBubblesAsRuntimeException() {
    let body = r#"{"error":{"status":"INTERNAL","message":"kaboom"}}"#;
    encryption_error("HTTP 500", response(500, body));
}

#[test]
fn testClientErrorIsReportedByAnUnbufferedClient() {
    let body = r#"{"error":{"code":400,"status":"INVALID_ARGUMENT","message":"The request payload is too large."}}"#;
    let client = unbuffered(&single(BASE, response(400, body)));
    let result = kms(client).encrypt(KEY.as_bytes(), b"hello", b"");
    assert_throws_message(
        RUNTIME,
        "Google Cloud KMS request failed (HTTP 400): \"The request payload is too large.\".",
        result,
    );
}

#[test]
fn testNonJsonErrorBodySurfacesAsRuntimeExceptionWithoutTheBody() {
    let answer = response(503, "<html>load balancer error page</html>");
    assert!(!encryption_error("HTTP 503", answer).contains("<html>"));
}

#[test]
fn testRedirectResponseSurfacesAsRuntimeException() {
    let answer = response(301, "<html>moved</html>");
    assert!(!encryption_error("HTTP 301", answer).contains("<html>"));
}

#[test]
fn testRedirectsAreNotFollowed() {
    let answer = redirection();
    let mut options = PhpArray::new();
    options.insert("max_redirects", Value::Int(20));
    let client = single(BASE, Arc::clone(&answer)).with_options(options);
    let result = kms(Arc::new(client.unwrap())).encrypt(KEY.as_bytes(), b"hello", b"");
    assert_throws(RUNTIME, result);
    let options = answer.get_request_options();
    assert_eq!(
        Some(&Value::Int(0)),
        options.get(&Key::from("max_redirects"))
    );
}

#[test]
fn testGenerateDataKeyDrawsLocallyAndCallsEncrypt() {
    let (client, requests) = mock(BASE, |_, _| encrypted_response("V3JhcHBlZERlaw=="));
    let data_key = kms(client).generate_data_key(KEY.as_bytes(), 32, b"");
    let request = requests.one();
    assert_eq!(format!("{BASE}{KEY}:encrypt"), request.url);
    assert_eq!(
        Ciphertext::new("V3JhcHBlZERlaw==", KEY),
        data_key.unwrap().wrapped
    );
    let sent = request.field("plaintext").unwrap();
    assert_eq!(32, base64::decode_strict(sent.as_bytes()).unwrap().len());
}

#[test]
fn testGenerateDataKeyRejectsTooShortLengths() {
    let result = kms(never(BASE)).generate_data_key(KEY.as_bytes(), 8, b"");
    assert_throws(INVALID_ARGUMENT, result);
}

#[test]
fn testWrapDataKeyCallsEncrypt() {
    let (client, requests) = mock(BASE, |_, _| encrypted_response("V3JhcHBlZERlaw=="));
    let wrapped = kms(client).wrap_data_key(KEY.as_bytes(), &[0xab; 32], AAD);
    let request = requests.one();
    assert_eq!(format!("{BASE}{KEY}:encrypt"), request.url);
    let body = format!(
        r#"{{"plaintext":"{}","plaintextCrc32c":"{}","additionalAuthenticatedData":"{}","additionalAuthenticatedDataCrc32c":"963634433"}}"#,
        base64::encode(&[0xab; 32]),
        crc32c(&[0xab; 32]),
        base64::encode(AAD)
    );
    assert_eq!(decoded(&body), request.json());
    assert_eq!(Ciphertext::new("V3JhcHBlZERlaw==", KEY), wrapped.unwrap());
}

#[test]
fn testUnwrapDataKeyDecodesPlaintext() {
    let kms = kms(single(BASE, opened(&[0xab; 32])));
    let wrapped = Ciphertext::new("V3JhcHBlZERlaw==", KEY);
    let data_key = kms.unwrap_data_key(&wrapped, b"").unwrap();
    assert_eq!(vec![0xab; 32], plaintext(&data_key));
}

/// `provideMalformedKeyIds()`.
fn malformed_key_ids() -> [String; 5] {
    let query = format!("{KEY}?x=1#f");
    [
        "https://attacker.example/steal",
        "../../other",
        &query,
        "master",
        "",
    ]
    .map(String::from)
}

const SHAPE: &str = "projects/<project>/locations/<location>/keyRings/<ring>/cryptoKeys/<key>";

#[test]
fn testEncryptRejectsAMalformedKeyIdWithoutSendingARequest() {
    for key_id in malformed_key_ids() {
        let result = kms(never(BASE)).encrypt(key_id.as_bytes(), b"hello", b"");
        assert_throws_message(INVALID_ARGUMENT, SHAPE, result);
    }
}

#[test]
fn testGenerateDataKeyRejectsAMalformedKeyIdWithoutSendingARequest() {
    for key_id in malformed_key_ids() {
        let result = kms(never(BASE)).generate_data_key(key_id.as_bytes(), 32, b"");
        assert_throws_message(INVALID_ARGUMENT, SHAPE, result);
    }
}

#[test]
fn testDecryptRejectsAMalformedKeyIdAsADecryptionFailure() {
    for key_id in malformed_key_ids() {
        let result = kms(never(BASE)).decrypt(&Ciphertext::new("blob", key_id), b"");
        assert_throws(DECRYPTION_FAILED, result);
    }
}

#[test]
fn testUnwrapDataKeyRejectsAMalformedKeyIdAsADecryptionFailure() {
    for key_id in malformed_key_ids() {
        let wrapped = Ciphertext::new("blob", key_id);
        let result = kms(never(BASE)).unwrap_data_key(&wrapped, b"");
        assert_throws(DECRYPTION_FAILED, result);
    }
}

#[test]
fn testEncryptAcceptsAKeyIdPinnedToACryptoKeyVersion() {
    let (client, requests) = mock(BASE, |_, _| encrypted_with("ct", "3"));
    let key_id = format!("{KEY}/cryptoKeyVersions/3");
    let ciphertext = kms(client).encrypt(key_id.as_bytes(), b"hello", b"");
    assert_eq!(format!("{BASE}{key_id}:encrypt"), requests.one().url);
    assert_eq!(Ciphertext::new("ct", key_id), ciphertext.unwrap());
}

#[test]
fn testTransportErrorWhileReadingTheBodySurfacesAsRuntimeException() {
    let ciphertext = Ciphertext::new("blob", KEY);
    let result = kms(single(BASE, cut(200, "{\"pla"))).decrypt(&ciphertext, b"");
    assert_throws_message(RUNTIME, "HTTP 200", result);
}

#[test]
fn testTransportErrorWhileReadingAnErrorBodySurfacesAsRuntimeException() {
    encryption_error("HTTP 500", cut(500, "{\"err"));
}

#[test]
fn testArrayValuedErrorMessageIsReportedAsUnknown() {
    let answer = response(429, r#"{"error":{"message":{"x":1}}}"#);
    encryption_error("(HTTP 429): \"unknown error\"", answer);
}

#[test]
fn testDecryptOfAnEmptyPlaintextReturnsAnEmptyString() {
    // the JSON of proto3 leaves out an empty field, so only the checksum
    // is there
    let answer = ok(format!(
        r#"{{"name":"{KEY}/cryptoKeyVersions/1","plaintextCrc32c":"0"}}"#
    ));
    let result = kms(single(BASE, answer)).decrypt(&Ciphertext::new("blob", KEY), b"");
    assert_eq!(b"", &*result.unwrap());
}
