//! Port of Symfony\Component\Mailer\Bridge\Google\Tests\TokenManagerTest.php.
//!
//! Upstream: symfony/google-mailer Tests/TokenManagerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Key, Value, vars};
use php2rs_rustfony_google_mailer::TokenManager;
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::signature::Verifier as _;
use symfony_clock::Seconds;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::exception::{Class, Error};
use symfony_mailer::test::api::{at, callback_client, get, json_response, mock_client, string_of};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;

use crate::support::{PRIVATE_KEY, json, jwt_part};

const HTTP_TRANSPORT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\HttpTransportException";

fn manager_with_key(private_key: &str, client: SharedHttpClient) -> TokenManager {
    TokenManager::new(
        "service@example.iam.gserviceaccount.com",
        private_key,
        "user@example.com",
        client,
    )
}

fn manager(client: SharedHttpClient) -> TokenManager {
    manager_with_key(PRIVATE_KEY, client)
}

/// A client that answers with the tokens `t1`, `t2`, ..., and the number of
/// its requests.
fn counting_client(expires_in: i64) -> (SharedHttpClient, Arc<AtomicUsize>) {
    let counter = Arc::new(AtomicUsize::new(0));
    let requests = Arc::clone(&counter);
    let client = callback_client(move |_, _, _| {
        let number = requests.fetch_add(1, Ordering::SeqCst) + 1;
        json(&format!(
            r#"{{"access_token": "t{number}", "expires_in": {expires_in}}}"#
        ))
    });
    (client, counter)
}

#[test]
fn testTokenRetrieved() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://oauth2.googleapis.com/token", url);

        let body = vars::parse_str(string_of(at(options, "body")).as_bytes());

        assert_eq!(
            "urn:ietf:params:oauth:grant-type:jwt-bearer",
            string_of(at(&body, "grant_type"))
        );
        assert!(body.contains_key(&Key::from("assertion")));

        // Verify JWT structure (header.claims.signature)
        let assertion = string_of(at(&body, "assertion"));
        let jwt_parts: Vec<&str> = assertion.split('.').collect();
        assert_eq!(3, jwt_parts.len());

        // Decode and verify header
        let header = jwt_part(jwt_parts[0]);
        assert_eq!("RS256", string_of(get(&header, "alg")));
        assert_eq!("JWT", string_of(get(&header, "typ")));

        // Decode and verify claims
        let claims = jwt_part(jwt_parts[1]);
        for (claim, expected) in [
            ("iss", "service@example.iam.gserviceaccount.com"),
            ("sub", "user@example.com"),
            ("scope", "https://www.googleapis.com/auth/gmail.send"),
            ("aud", "https://oauth2.googleapis.com/token"),
        ] {
            assert_eq!(&Value::from(expected), get(&claims, claim));
        }

        // Rust's own check: the signature is the one of the key
        let signature = php2rs_compatibility_tools::value::base64::decode(
            jwt_parts[2].replace('-', "+").replace('_', "/").as_bytes(),
        );
        let key = rsa::PrivateKey::from_pkcs8_pem(PRIVATE_KEY).expect("a key");
        rsa::pkcs1v15::VerifyingKey::<sha2::Sha256>::new(key.to_public_key())
            .verify(
                format!("{}.{}", jwt_parts[0], jwt_parts[1]).as_bytes(),
                &rsa::pkcs1v15::Signature::try_from(signature.as_slice()).expect("a signature"),
            )
            .expect("a good signature");

        json(r#"{"access_token": "ACCESSTOKEN", "expires_in": 3599}"#)
    });

    assert_eq!("ACCESSTOKEN", manager(client).get_token().expect("a token"));
}

#[test]
fn testTokenCached() {
    let (client, counter) = counting_client(3599);
    let manager = manager(client);

    assert_eq!("t1", manager.get_token().expect("a token"));
    assert_eq!("t1", manager.get_token().expect("a token"));
    assert_eq!(1, counter.load(Ordering::SeqCst));
}

#[test]
fn testTokenExpired() {
    let _guard = ClockSensitiveTrait::before_test();
    let (client, counter) = counting_client(3599);
    let clock = ClockSensitiveTrait::mock_time("2025-07-31 11:00").expect("a clock");
    let manager = manager(client);

    assert_eq!("t1", manager.get_token().expect("a token"));
    clock.sleep(Seconds::Int(1800)).unwrap();
    assert_eq!("t1", manager.get_token().expect("a token"));
    clock.sleep(Seconds::Int(1800)).unwrap();
    assert_eq!("t2", manager.get_token().expect("a token"));
    assert_eq!(2, counter.load(Ordering::SeqCst));
}

#[test]
fn testTokenRefreshedOneMinuteBeforeExpiry() {
    let _guard = ClockSensitiveTrait::before_test();
    let (client, counter) = counting_client(3600);
    let clock = ClockSensitiveTrait::mock_time("2025-07-31 11:00").expect("a clock");
    let manager = manager(client);

    assert_eq!("t1", manager.get_token().expect("a token"));
    // 30 seconds before expiry, within the one-minute leeway
    clock.sleep(Seconds::Int(3570)).unwrap();
    assert_eq!("t2", manager.get_token().expect("a token"));
    assert_eq!(2, counter.load(Ordering::SeqCst));
}

/// The exception of `getToken()` for this response.
fn error(response: impl Fn() -> Returned + Send + Sync + 'static) -> Error {
    manager(callback_client(move |_, _, _| response()))
        .get_token()
        .expect_err("an HttpTransportException")
}

#[test]
fn testIncompleteTokenResponseThrown() {
    let error = error(|| json(r#"{"access_token": "ACCESSTOKEN"}"#));

    assert!(error.is_a(HTTP_TRANSPORT_EXCEPTION));
    assert_eq!(
        "The Google OAuth2 server response misses the \"access_token\" or \"expires_in\" key.",
        error.message()
    );
}

#[test]
fn testNonSuccessCodeThrown() {
    let error = error(|| json_response(&Value::from(""), 503));

    assert!(error.is_a(HTTP_TRANSPORT_EXCEPTION));
    assert!(
        error
            .message()
            .starts_with("Unable to authenticate with Google")
    );
}

#[test]
fn testInvalidPrivateKey() {
    let error = manager_with_key("invalid-private-key", mock_client())
        .get_token()
        .expect_err("an InvalidArgumentException");

    assert_eq!(&Class::InvalidArgument, error.class());
    assert!(error.message().contains("Invalid private key"));
}
