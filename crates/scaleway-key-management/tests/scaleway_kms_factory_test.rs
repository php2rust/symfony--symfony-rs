//! Port of Symfony\Component\KeyManagement\Bridge\Scaleway\Tests\ScalewayKmsFactoryTest.php.
//!
//! Upstream: symfony/scaleway-key-management Tests/ScalewayKmsFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_scaleway_key_management::{ScalewayKms, ScalewayKmsFactory};
use rstest::rstest;
use symfony_http_client::shared::ConfigurableClient;
use symfony_key_management::exception::{INVALID_ARGUMENT, UNSUPPORTED_SCHEME};
use symfony_key_management::factory::KmsFactoryInterface as _;
use symfony_key_management::{Dsn, EncrypterInterface as _};

use crate::support::{
    Request, assert_throws, assert_throws_message, float, mock_with, ok, with_own_timeouts,
};

const KEY_ID: &str = "11111111-2222-3333-4444-555555555555";
const ANSWER: &str =
    r#"{"key_id":"11111111-2222-3333-4444-555555555555","ciphertext":"c2NhbGV3YXk="}"#;

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

/// `encryptThrough($dsn)`.
fn encrypt_through(text: &str) -> Request {
    let (client, requests) = mock_with(None, |_, _| ok(ANSWER));
    let factory = ScalewayKmsFactory::new(Some(Arc::new(client)));
    let kms = factory.create_kms(&dsn(text)).unwrap();
    kms.encrypt(KEY_ID.as_bytes(), b"hello", b"").unwrap();
    requests.one()
}

#[test]
fn testSupportsTheScalewayKmsScheme() {
    let dsn = dsn("scaleway-kms://secret@default?region=fr-par");
    assert!(ScalewayKmsFactory::default().supports(&dsn));
}

#[test]
fn testRejectsForeignSchemes() {
    assert!(!ScalewayKmsFactory::default().supports(&dsn("sodium://?keys[a]=AAAA")));
}

#[test]
fn testCreateOnUnsupportedSchemeThrows() {
    let result = ScalewayKmsFactory::default().create(&dsn("sodium://?keys[a]=AAAA"));
    assert_throws(UNSUPPORTED_SCHEME, result);
}

#[test]
fn testCreateBuildsScalewayKmsWithoutAClient() {
    let dsn = dsn("scaleway-kms://secret@default?region=fr-par");
    let kms = ScalewayKmsFactory::default().create(&dsn).unwrap();
    assert_eq!(ScalewayKms::CLASS, kms.class());
}

#[test]
fn testDefaultHostTargetsThePublicApiInTheGivenRegion() {
    let request = encrypt_through("scaleway-kms://scw-secret@default?region=nl-ams");
    assert_eq!(
        format!(
            "https://api.scaleway.com/key-manager/v1alpha1/regions/nl-ams/keys/{KEY_ID}/encrypt"
        ),
        request.url
    );
    assert_eq!(Some("scw-secret"), request.header("X-Auth-Token"));
}

#[test]
fn testCustomHostIsUsedAsTheEndpoint() {
    let request = encrypt_through("scaleway-kms://scw-secret@kms.example.com:8443?region=pl-waw");
    assert_eq!(
        format!(
            "https://kms.example.com:8443/key-manager/v1alpha1/regions/pl-waw/keys/{KEY_ID}/encrypt"
        ),
        request.url
    );
}

#[rstest]
#[case::missing_secret_key("scaleway-kms://default?region=fr-par", "secret key")]
#[case::project_id_and_secret_key(
    "scaleway-kms://project-id:secret@default?region=fr-par",
    "The \"scaleway-kms://\" DSN must not include a password: put the Scaleway secret key in the user component (e.g. \"scaleway-kms://<secret_key>@default?region=fr-par\"); the project id is not needed."
)]
#[case::missing_region("scaleway-kms://secret@default", "\"region\" option")]
#[case::malformed_region("scaleway-kms://secret@default?region=../fr-par", "\"region\" option")]
#[case::unknown_option(
    "scaleway-kms://secret@default?region=fr-par&zone=fr-par-1",
    "Unknown option \"zone\""
)]
#[case::array_option("scaleway-kms://secret@default?region[]=fr-par", "\"region\" option")]
#[case::zero_timeout(
    "scaleway-kms://secret@default?region=fr-par&timeout=0",
    "\"timeout\" option"
)]
#[case::non_numeric_max_duration(
    "scaleway-kms://secret@default?region=fr-par&max_duration=soon",
    "\"max_duration\" option"
)]
fn testInvalidDsnIsRejected(#[case] text: &str, #[case] message: &str) {
    let result = ScalewayKmsFactory::default().create(&dsn(text));
    assert_throws_message(INVALID_ARGUMENT, message, result);
}

#[test]
fn testTimeoutOptionsOverrideTheClientTimeouts() {
    let request = encrypt_through(
        "scaleway-kms://scw-secret@default?region=fr-par&timeout=2.5&max_duration=7",
    );
    assert_eq!([2.5, 7.0], request.timeouts());
}

#[test]
fn testTheGivenHttpClientKeepsItsOwnTimeouts() {
    let (client, requests) = mock_with(None, |_, _| ok(ANSWER));
    let client: Arc<dyn ConfigurableClient> = with_own_timeouts(&client);
    let kms = ScalewayKmsFactory::new(Some(client))
        .create(&dsn("scaleway-kms://scw-secret@default?region=fr-par"))
        .unwrap();
    kms.encrypt(KEY_ID.as_bytes(), b"hello", b"").unwrap();
    assert_eq!([42.0, 120.0], requests.one().timeouts());
}

/// The options of the client that the factory makes.
fn default_options(text: &str) -> [Option<Value>; 3] {
    let kms = ScalewayKmsFactory::default()
        .create_kms(&dsn(text))
        .unwrap();
    let options = kms.client().default_options().unwrap();
    ["timeout", "max_duration", "max_redirects"].map(|name| options.get(&Key::from(name)).cloned())
}

#[test]
fn testTheClientBuiltByTheFactoryHasDefaultTimeouts() {
    let [timeout, max_duration, max_redirects] =
        default_options("scaleway-kms://scw-secret@default?region=fr-par");
    assert_eq!(
        [5.0, 10.0],
        [&timeout, &max_duration].map(|v| float(v.as_ref()))
    );
    assert_eq!(Some(Value::Int(0)), max_redirects);
}

#[test]
fn testTimeoutOptionsOverrideTheDefaultsOfTheClientBuiltByTheFactory() {
    let [timeout, max_duration, _] = default_options(
        "scaleway-kms://scw-secret@default?region=fr-par&timeout=3&max_duration=60",
    );
    assert_eq!(
        [3.0, 60.0],
        [&timeout, &max_duration].map(|v| float(v.as_ref()))
    );
}
