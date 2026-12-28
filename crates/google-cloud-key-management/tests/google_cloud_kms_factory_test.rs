//! Port of Symfony\Component\KeyManagement\Bridge\GoogleCloudKms\Tests\GoogleCloudKmsFactoryTest.php.
//!
//! Upstream: symfony/google-cloud-key-management Tests/GoogleCloudKmsFactoryTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::url::{bin2hex, urlencode};
use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_google_cloud_key_management::{GoogleCloudKms, GoogleCloudKmsFactory};
use rstest::rstest;
use symfony_http_client::MockHttpClient;
use symfony_key_management::Dsn;
use symfony_key_management::crypto::random_bytes;
use symfony_key_management::exception::{INVALID_ARGUMENT, UNSUPPORTED_SCHEME};
use symfony_key_management::factory::KmsFactoryInterface as _;

use crate::google_cloud_kms_test::{KEY, encrypted_response};
use crate::service_account_token_provider_test::PRIVATE_KEY;
use crate::support::{
    Request, Requests, assert_throws, assert_throws_message, float, mock_with, ok,
    with_own_timeouts,
};

/// The key file of a service account (`setUp()`, `tearDown()`).
struct Credentials(PathBuf);

impl Credentials {
    fn new() -> Self {
        let id = String::from_utf8(bin2hex(&random_bytes(8).unwrap())).unwrap();
        let path = std::env::temp_dir().join(format!("symfony-gcp-kms-{id}.json"));
        let key = PRIVATE_KEY.replace('\n', "\\n");
        let json = format!(
            r#"{{"type":"service_account","client_email":"sa@my-proj.iam.gserviceaccount.com","private_key":"{key}"}}"#
        );
        std::fs::write(&path, json).unwrap();
        Self(path)
    }

    /// `gcp-kms://$host?credentials=…$options`.
    fn dsn(&self, host: &str, options: &str) -> Dsn {
        let path = urlencode(&php2rs_compatibility_tools::value::path::from_path(&self.0));
        let path = String::from_utf8(path).unwrap();
        dsn(&format!("gcp-kms://{host}?credentials={path}{options}"))
    }
}

impl Drop for Credentials {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

#[track_caller]
fn assert_refused(message: &str, dsn: &Dsn) {
    let result = GoogleCloudKmsFactory::default().create(dsn);
    assert_throws_message(INVALID_ARGUMENT, message, result);
}

/// A client of the token endpoint and of Cloud KMS.
fn google() -> (MockHttpClient, Requests) {
    mock_with(None, |request, _| {
        if request.url.contains("oauth2.googleapis.com") {
            ok(r#"{"access_token":"TOKEN","expires_in":3600}"#)
        } else {
            encrypted_response("Q2lwaGVyRnJvbUdjcA==")
        }
    })
}

#[test]
fn testSupportsTheGcpScheme() {
    let dsn = dsn("gcp-kms://default?credentials=/tmp/sa.json");
    assert!(GoogleCloudKmsFactory::default().supports(&dsn));
}

#[test]
fn testRejectsForeignSchemes() {
    let dsn = dsn("aws-kms://default?region=eu-west-1");
    assert!(!GoogleCloudKmsFactory::default().supports(&dsn));
}

#[test]
fn testCreateOnUnsupportedSchemeThrows() {
    let dsn = dsn("aws-kms://default?region=eu-west-1");
    let result = GoogleCloudKmsFactory::default().create(&dsn);
    assert_throws(UNSUPPORTED_SCHEME, result);
}

#[test]
fn testCreateBuildsGoogleCloudKms() {
    let credentials = Credentials::new();
    let kms = GoogleCloudKmsFactory::default()
        .create(&credentials.dsn("default", ""))
        .unwrap();
    assert_eq!(GoogleCloudKms::CLASS, kms.class());
}

#[test]
fn testHostIsRequired() {
    let mut dsn = Dsn::new("gcp-kms");
    dsn.options
        .insert("credentials", Value::from("/tmp/sa.json"));
    assert_refused("host", &dsn);
}

#[test]
fn testCredentialsOptionIsRequired() {
    assert_refused("credentials", &dsn("gcp-kms://default"));
}

#[test]
fn testUnknownDsnOptionIsRejected() {
    assert_refused(
        "Unknown option \"credential\"",
        &dsn("gcp-kms://default?credential=/tmp/sa.json"),
    );
}

#[test]
fn testArrayDsnOptionIsRejected() {
    assert_refused(
        "\"credentials\" option",
        &dsn("gcp-kms://default?credentials[]=/tmp/sa.json"),
    );
}

#[test]
fn testMissingCredentialsFileSurfaces() {
    let dsn = dsn("gcp-kms://default?credentials=/nope/missing.json");
    let result = GoogleCloudKmsFactory::default().create(&dsn);
    assert_throws(INVALID_ARGUMENT, result);
}

#[test]
fn testTheGivenHttpClientIsScopedToTheDsn() {
    let (client, requests) = google();
    let credentials = Credentials::new();
    let kms = GoogleCloudKmsFactory::new(Some(Arc::new(client)))
        .create(&credentials.dsn("kms.local:8443/v2/", ""))
        .unwrap();
    kms.encrypt(KEY.as_bytes(), b"hello", b"").unwrap();
    assert_eq!(
        vec![
            "https://oauth2.googleapis.com/token".to_owned(),
            format!("https://kms.local:8443/v2/{KEY}:encrypt"),
        ],
        requests.urls()
    );
}

/// The timeouts of both requests of an encryption.
fn timeouts(factory: &GoogleCloudKmsFactory, requests: &Requests, options: &str) -> Vec<[f64; 2]> {
    let credentials = Credentials::new();
    let kms = factory
        .create(&credentials.dsn("default", options))
        .unwrap();
    kms.encrypt(KEY.as_bytes(), b"hello", b"").unwrap();
    requests.all().iter().map(Request::timeouts).collect()
}

#[test]
fn testTimeoutOptionsAreAppliedToTheGivenHttpClient() {
    let (client, requests) = google();
    let factory = GoogleCloudKmsFactory::new(Some(Arc::new(client)));
    assert_eq!(
        vec![[2.5, 7.0]; 2],
        timeouts(&factory, &requests, "&timeout=2.5&max_duration=7")
    );
}

#[test]
fn testTheGivenHttpClientKeepsItsOwnTimeouts() {
    let (client, requests) = google();
    let factory = GoogleCloudKmsFactory::new(Some(with_own_timeouts(&client)));
    assert_eq!(vec![[42.0, 120.0]; 2], timeouts(&factory, &requests, ""));
}

/// The options of the client that the factory makes.
fn default_options(options: &str) -> ([f64; 2], Option<Value>) {
    let credentials = Credentials::new();
    let kms = GoogleCloudKmsFactory::default()
        .create_kms(&credentials.dsn("default", options))
        .unwrap();
    let options = kms.client().default_options().unwrap();
    let option = |name: &str| options.get(&Key::from(name));
    (
        [float(option("timeout")), float(option("max_duration"))],
        option("max_redirects").cloned(),
    )
}

#[test]
fn testTheClientBuiltByTheFactoryHasDefaultTimeouts() {
    assert_eq!(([5.0, 10.0], Some(Value::Int(0))), default_options(""));
}

#[test]
fn testTimeoutOptionsOverrideTheDefaultsOfTheClientBuiltByTheFactory() {
    let (timeouts, _) = default_options("&timeout=3&max_duration=60");
    assert_eq!([3.0, 60.0], timeouts);
}

#[rstest]
#[case("timeout=0", "timeout")]
#[case("timeout=-1", "timeout")]
#[case("timeout=abc", "timeout")]
#[case("timeout=1e999", "timeout")]
#[case("max_duration=0", "max_duration")]
#[case("max_duration=-5", "max_duration")]
fn testInvalidTimeoutOptionIsRejected(#[case] query: &str, #[case] option: &str) {
    assert_refused(
        &format!("The \"{option}\" option of the \"gcp-kms://\" DSN must be positive."),
        &dsn(&format!(
            "gcp-kms://default?credentials=/tmp/sa.json&{query}"
        )),
    );
}
