//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\Tests\TransitKmsFactoryTest.php.
//!
//! Upstream: symfony/hashicorp-vault-key-management Tests/TransitKmsFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_hashicorp_vault_key_management::{TransitKms, TransitKmsFactory};
use rstest::rstest;
use symfony_key_management::Dsn;
use symfony_key_management::exception::{INVALID_ARGUMENT, UNSUPPORTED_SCHEME};
use symfony_key_management::factory::KmsFactoryInterface as _;

use crate::support::{
    Request, assert_throws, assert_throws_message, float, mock_with, ok, with_own_timeouts,
};

const ANSWER: &str = r#"{"data":{"ciphertext":"vault:v1:abc"}}"#;

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

/// The request of `encrypt('app', 'hello')`.
fn encrypt_through(text: &str) -> Request {
    let (client, requests) = mock_with(None, |_, _| ok(ANSWER));
    let factory = TransitKmsFactory::new(Some(Arc::new(client)));
    let kms = factory.create(&dsn(text)).unwrap();
    kms.encrypt(b"app", b"hello", b"").unwrap();
    requests.one()
}

#[track_caller]
fn assert_refused(message: &str, text: &str) {
    let result = TransitKmsFactory::default().create(&dsn(text));
    assert_throws_message(INVALID_ARGUMENT, message, result);
}

#[track_caller]
fn assert_builds(text: &str) {
    let kms = TransitKmsFactory::default().create(&dsn(text)).unwrap();
    assert_eq!(TransitKms::CLASS, kms.class());
}

#[test]
fn testSupportsTheVaultScheme() {
    let dsn = dsn("hashicorp-vault-transit://t@vault.example.com");
    assert!(TransitKmsFactory::default().supports(&dsn));
}

#[test]
fn testRejectsForeignSchemes() {
    assert!(!TransitKmsFactory::default().supports(&dsn("sodium://?keys[a]=AAAA")));
}

#[test]
fn testCreateOnUnsupportedSchemeThrows() {
    let result = TransitKmsFactory::default().create(&dsn("sodium://?keys[a]=AAAA"));
    assert_throws(UNSUPPORTED_SCHEME, result);
}

#[test]
fn testCreateBuildsTransitKms() {
    assert_builds(
        "hashicorp-vault-transit://t@vault.example.com:8200/v1/?mount=transit&namespace=tenant-a",
    );
}

#[test]
fn testSchemeOptionAcceptsHttpForLocalDevSandboxes() {
    assert_builds("hashicorp-vault-transit://t@127.0.0.1:8200/v1/?scheme=http");
}

#[test]
fn testSchemeOptionRejectsArbitraryValues() {
    assert_refused(
        "\"scheme\" option",
        "hashicorp-vault-transit://t@vault.local/v1/?scheme=ftp",
    );
}

#[test]
fn testUnknownDsnOptionIsRejected() {
    assert_refused(
        "Unknown option \"mont\"",
        "hashicorp-vault-transit://t@vault.local/v1/?mont=transit",
    );
}

#[test]
fn testArrayDsnOptionIsRejected() {
    assert_refused(
        "\"mount\" option",
        "hashicorp-vault-transit://t@vault.local/v1/?mount[]=transit",
    );
}

#[test]
fn testHostIsRequired() {
    assert_refused("Vault host", "hashicorp-vault-transit:///v1/");
}

#[test]
fn testTokenIsRequired() {
    assert_refused("Vault token", "hashicorp-vault-transit://vault.example.com");
}

#[test]
fn testTheGivenHttpClientIsScopedToTheDsn() {
    let request = encrypt_through("hashicorp-vault-transit://s.token@vault.local:8200/v1/");
    assert_eq!(
        "https://vault.local:8200/v1/transit/encrypt/app",
        request.url
    );
}

#[test]
fn testTheDsnTokenIsSentToVault() {
    let request = encrypt_through("hashicorp-vault-transit://s.token@vault.local:8200/v1/");
    assert_eq!(Some("s.token"), request.header("X-Vault-Token"));
}

#[test]
fn testTimeoutOptionsAreAppliedToTheGivenHttpClient() {
    let request = encrypt_through(
        "hashicorp-vault-transit://s.token@vault.local:8200/v1/?timeout=2.5&max_duration=7",
    );
    assert_eq!([2.5, 7.0], request.timeouts());
}

#[test]
fn testTheGivenHttpClientKeepsItsOwnTimeouts() {
    let (client, requests) = mock_with(None, |_, _| ok(ANSWER));
    let kms = TransitKmsFactory::new(Some(with_own_timeouts(&client)))
        .create(&dsn(
            "hashicorp-vault-transit://s.token@vault.local:8200/v1/",
        ))
        .unwrap();
    kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!([42.0, 120.0], requests.one().timeouts());
}

/// The options of the client that the factory makes.
fn default_options(text: &str) -> ([f64; 2], Option<Value>) {
    let kms = TransitKmsFactory::default().create_kms(&dsn(text)).unwrap();
    let options = kms.client().default_options().unwrap();
    let option = |name: &str| options.get(&Key::from(name));
    (
        [float(option("timeout")), float(option("max_duration"))],
        option("max_redirects").cloned(),
    )
}

#[test]
fn testTheClientBuiltByTheFactoryHasDefaultTimeouts() {
    assert_eq!(
        ([5.0, 10.0], Some(Value::Int(0))),
        default_options("hashicorp-vault-transit://t@vault.example.com")
    );
}

#[test]
fn testTimeoutOptionsOverrideTheDefaultsOfTheClientBuiltByTheFactory() {
    let (timeouts, _) =
        default_options("hashicorp-vault-transit://t@vault.example.com?timeout=3&max_duration=60");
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
        &format!(
            "The \"{option}\" option of the \"hashicorp-vault-transit://\" DSN must be positive."
        ),
        &format!("hashicorp-vault-transit://t@vault.local/v1/?{query}"),
    );
}
