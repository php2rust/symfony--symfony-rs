//! Port of Symfony\Component\KeyManagement\Bridge\GoogleCloudKms\Tests\ServiceAccountTokenProviderTest.php.
//!
//! Upstream: symfony/google-cloud-key-management Tests/ServiceAccountTokenProviderTest.php

use std::sync::Arc;

use p256::pkcs8::EncodePrivateKey as _;
use php2rs_compatibility_tools::value::serialize::try_serialize;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, clock, vars};
use php2rs_rustfony_google_cloud_key_management::{
    ServiceAccountTokenProvider, TokenProviderInterface as _,
};
use rsa::pkcs8::DecodePublicKey as _;
use rsa::signature::Verifier as _;
use symfony_http_client::{HttpClientInterface as _, MockHttpClient, MockResponse};
use symfony_key_management::base64_url_safe;
use symfony_key_management::exception::{INVALID_ARGUMENT, LOGIC, RUNTIME};

use crate::support::{
    assert_throws, assert_throws_message, cut, decoded, mock, never, ok, redirection, response,
    single,
};

const BASE: &str = "https://cloudkms.googleapis.com/v1/";
pub const PRIVATE_KEY: &str = include_str!("fixtures/private_key.pem");
const PUBLIC_KEY: &str = include_str!("fixtures/public_key.pem");

fn provider(client: Arc<MockHttpClient>) -> ServiceAccountTokenProvider {
    ServiceAccountTokenProvider::new(client, "sa@x.iam.gserviceaccount.com", PRIVATE_KEY)
}

fn token(provider: &ServiceAccountTokenProvider) -> String {
    let token = provider.get_token().unwrap();
    token.to_string_lossy().into_owned()
}

/// A provider whose endpoint gives `response`.
fn answered(response: Arc<MockResponse>) -> ServiceAccountTokenProvider {
    provider(single(BASE, response))
}

#[test]
fn testTokenIsObtainedByPostingASignedJwtAssertion() {
    let (client, requests) = mock(BASE, |_, _| {
        ok(r#"{"access_token":"ya29.token","expires_in":3600,"token_type":"Bearer"}"#)
    });
    let email = "sa@my-proj.iam.gserviceaccount.com";
    let provider = ServiceAccountTokenProvider::new(client, email, PRIVATE_KEY);
    let before = clock::time();
    assert_eq!("ya29.token", token(&provider));
    let after = clock::time();

    let request = requests.one();
    assert_eq!("POST", request.method);
    assert_eq!("https://oauth2.googleapis.com/token", request.url);
    let form = vars::parse_str(request.body.as_bytes());
    let field = |name: &str| {
        let value = form.get(&Key::from(name)).unwrap();
        value.as_string().unwrap().to_string_lossy().into_owned()
    };
    assert_eq!(
        "urn:ietf:params:oauth:grant-type:jwt-bearer",
        field("grant_type")
    );
    let assertion = field("assertion");
    let (input, signature) = assertion.rsplit_once('.').unwrap();
    let (header, claims) = input.split_once('.').unwrap();
    let part = |text: &str| {
        let json = base64_url_safe::decode(text.as_bytes()).unwrap();
        decoded(&String::from_utf8(json).unwrap())
    };
    assert_eq!(decoded(r#"{"alg":"RS256","typ":"JWT"}"#), part(header));

    let claims = part(claims);
    let claim = |name: &str| claims.get(&Key::from(name)).unwrap();
    assert_eq!(&Value::from(email), claim("iss"));
    assert_eq!(
        &Value::from("https://www.googleapis.com/auth/cloudkms"),
        claim("scope")
    );
    assert_eq!(
        &Value::from("https://oauth2.googleapis.com/token"),
        claim("aud")
    );
    let [Value::Int(issued), Value::Int(expires)] = [claim("iat"), claim("exp")] else {
        panic!("no integers: {claims:?}");
    };
    assert!((before - 10..=after - 10).contains(issued));
    assert_eq!(3600, expires - issued);

    let key = rsa::PublicKey::from_public_key_pem(PUBLIC_KEY).unwrap();
    let key = rsa::pkcs1v15::VerifyingKey::<sha2::Sha256>::new(key);
    let signature = base64_url_safe::decode(signature.as_bytes()).unwrap();
    let signature = rsa::pkcs1v15::Signature::try_from(&*signature).unwrap();
    key.verify(input.as_bytes(), &signature).unwrap();
}

#[test]
fn testTokenIsCachedAcrossCalls() {
    let (client, requests) = mock(BASE, |_, _| {
        ok(r#"{"access_token":"cached","expires_in":3600}"#)
    });
    let provider = provider(client);
    token(&provider);
    token(&provider);
    token(&provider);
    assert_eq!(1, requests.count());
}

#[test]
fn testOnlyTheMatchingCachedTokenIsInvalidated() {
    let (client, requests) = mock(BASE, |_, count| {
        ok(format!(
            r#"{{"access_token":"T{count}","expires_in":3600}}"#
        ))
    });
    let provider = provider(client);
    provider.invalidate_token(b"missing");
    assert_eq!(0, requests.count());
    assert_eq!("T1", token(&provider));

    provider.invalidate_token(b"older");
    assert_eq!("T1", token(&provider));
    assert_eq!(1, requests.count());

    provider.invalidate_token(b"T1");
    assert_eq!(1, requests.count());
    assert_eq!("T2", token(&provider));
    provider.invalidate_token(b"T1");
    assert_eq!("T2", token(&provider));
    assert_eq!(2, requests.count());
}

#[test]
fn testHttpErrorSurfacesAsRuntimeException() {
    let body = r#"{"error":"invalid_grant","error_description":"bad signature"}"#;
    let result = answered(response(400, body)).get_token();
    assert_throws_message(RUNTIME, "HTTP 400", result);
}

fn with_key(pem: &str) -> ServiceAccountTokenProvider {
    ServiceAccountTokenProvider::new(never(BASE), "sa@x.iam.gserviceaccount.com", pem)
}

#[test]
fn testInvalidPrivateKeySurfaces() {
    assert_throws(INVALID_ARGUMENT, with_key("not a real PEM").get_token());
}

#[test]
fn testAnEcPrivateKeyIsRejected() {
    let key = p256::SecretKey::from_slice(&[7; 32]).unwrap();
    let pem = key.to_pkcs8_pem(p256::pkcs8::LineEnding::LF).unwrap();
    assert_throws_message(
        INVALID_ARGUMENT,
        "must be an RSA private key",
        with_key(&pem).get_token(),
    );
}

#[test]
fn testTransportErrorWhileReadingTheBodySurfacesAsRuntimeException() {
    let result = answered(cut(200, "{\"acc")).get_token();
    assert_throws_message(RUNTIME, "HTTP 200", result);
}

#[test]
fn testArrayValuedErrorDescriptionIsReportedAsUnknown() {
    let result = answered(response(400, r#"{"error_description":["a"]}"#)).get_token();
    assert_throws_message(RUNTIME, "(HTTP 400): \"unknown error\"", result);
}

#[track_caller]
fn assert_json_is_refused(message: &str, json: &str) {
    let result = ServiceAccountTokenProvider::from_json_string(never(BASE), json.as_bytes());
    assert_throws_message(INVALID_ARGUMENT, message, result);
}

#[test]
fn testFromJsonStringRequiresClientEmail() {
    assert_json_is_refused("client_email", r#"{"private_key":"-----BEGIN"}"#);
}

#[test]
fn testFromJsonStringRequiresPrivateKey() {
    assert_json_is_refused("private_key", r#"{"client_email":"sa@x"}"#);
}

#[test]
fn testFromJsonFileMissingPathSurfaces() {
    let result = ServiceAccountTokenProvider::from_json_file(never(BASE), b"/nope/missing.json");
    assert_throws(INVALID_ARGUMENT, result);
}

#[test]
fn testFromJsonStringRejectsInvalidJson() {
    assert_json_is_refused("not valid JSON", "{not valid");
}

#[test]
fn testNonJsonErrorBodySurfacesAsRuntimeExceptionWithoutTheBody() {
    let answer = response(503, "<html>load balancer error page</html>");
    let e = assert_throws_message(RUNTIME, "HTTP 503", answered(answer).get_token());
    assert!(!e.message.to_string_lossy().contains("<html>"));
}

#[test]
fn testRedirectResponseSurfacesAsRuntimeException() {
    let answer = response(301, "<html>moved</html>");
    let e = assert_throws_message(RUNTIME, "HTTP 301", answered(answer).get_token());
    assert!(!e.message.to_string_lossy().contains("<html>"));
}

#[test]
fn testRedirectsAreNotFollowed() {
    let answer = redirection();
    let mut options = PhpArray::new();
    options.insert("max_redirects", Value::Int(20));
    let client = single(BASE, Arc::clone(&answer)).with_options(options);
    assert_throws(RUNTIME, provider(Arc::new(client.unwrap())).get_token());
    let options = answer.get_request_options();
    assert_eq!(
        Some(&Value::Int(0)),
        options.get(&Key::from("max_redirects"))
    );
}

#[test]
fn testNumericStringExpiresInIsAccepted() {
    let answer = ok(r#"{"access_token":"ya29.token","expires_in":"3599"}"#);
    assert_eq!("ya29.token", token(&answered(answer)));
}

#[test]
fn testNoPrintingToolShowsThePrivateKey() {
    let provider = provider(never(BASE));
    let debug = format!("{provider:?}");
    let object = Value::new_object(provider);
    // What var_dump(), print_r() and var_export() read of an object.
    let properties = object.as_object().unwrap().properties();
    let printed = format!("{debug}{properties:?}{object:?}");
    assert!(printed.contains("sa@x.iam"), "{printed}");
    assert!(!printed.contains("PRIVATE KEY"), "{printed}");
}

#[test]
fn testSerializingIsRefused() {
    let object = Value::new_object(provider(never(BASE)));
    assert_throws_message(LOGIC, "cannot be serialized", try_serialize(&object));
}
