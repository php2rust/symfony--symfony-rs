//! Port of Symfony\Component\KeyManagement\Bridge\AzureKeyVault\Tests\AzureKeyVaultFactoryTest.php.
//!
//! PHP reads the audience and the options of the client by reflection. The
//! audience is read from the token request here.
//!
//! Upstream: symfony/azure-keyvault-key-management Tests/AzureKeyVaultFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpString, Value, vars};
use php2rs_rustfony_azure_keyvault_key_management::{AzureKeyVault, AzureKeyVaultFactory};
use rstest::rstest;
use symfony_http_client::MockHttpClient;
use symfony_key_management::Dsn;
use symfony_key_management::exception::{INVALID_ARGUMENT, UNSUPPORTED_SCHEME};
use symfony_key_management::factory::KmsFactoryInterface as _;

use crate::support::{
    Request, Requests, assert_throws, assert_throws_message, float, mock_with, ok,
    with_own_timeouts,
};

const VAULT_DSN: &str = "azure-keyvault://id:secret@my-vault.vault.azure.net?tenant=t";

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

#[track_caller]
fn assert_refused(message: &str, text: &str) {
    let result = AzureKeyVaultFactory::default().create(&dsn(text));
    assert_throws_message(INVALID_ARGUMENT, message, result);
}

#[track_caller]
fn assert_builds(text: &str) {
    let kms = AzureKeyVaultFactory::default().create(&dsn(text)).unwrap();
    assert_eq!(AzureKeyVault::CLASS, kms.class());
}

/// A client of Azure AD and of a vault.
fn azure() -> (MockHttpClient, Requests) {
    mock_with(None, |request, _| {
        if request.url.contains("/oauth2/") {
            ok(r#"{"access_token":"TOKEN","expires_in":3600}"#)
        } else {
            ok(
                r#"{"kid":"https://my-vault.vault.azure.net/keys/app/v1","value":"CipherFromAzure"}"#,
            )
        }
    })
}

#[test]
fn testSupportsTheAzureScheme() {
    assert!(AzureKeyVaultFactory::default().supports(&dsn(VAULT_DSN)));
}

#[test]
fn testRejectsForeignSchemes() {
    assert!(!AzureKeyVaultFactory::default().supports(&dsn("sodium://?keys[a]=AAAA")));
}

#[test]
fn testCreateOnUnsupportedSchemeThrows() {
    let result = AzureKeyVaultFactory::default().create(&dsn("sodium://?keys[a]=AAAA"));
    assert_throws(UNSUPPORTED_SCHEME, result);
}

#[test]
fn testCreateBuildsAzureKeyVault() {
    assert_builds(VAULT_DSN);
}

#[test]
fn testCreateAcceptsCustomAlgorithmAndApiVersion() {
    assert_builds(
        "azure-keyvault://id:secret@v.managedhsm.azure.net?tenant=t&algorithm=A256GCM&wrap_algorithm=A256KW&api_version=7.5",
    );
}

#[test]
fn testUnknownAlgorithmIsRejected() {
    assert_refused(
        "The \"algorithm\" option of the \"azure-keyvault://\" DSN must be one of \"RSA-OAEP-256\", \"A128GCM\", \"A192GCM\", \"A256GCM\", \"RSA-OAEP-265\" given.",
        &format!("{VAULT_DSN}&algorithm=RSA-OAEP-265"),
    );
}

#[test]
fn testUnknownWrapAlgorithmIsRejected() {
    assert_refused(
        "The \"wrap_algorithm\" option of the \"azure-keyvault://\" DSN must be one of \"RSA-OAEP-256\", \"A128GCM\", \"A192GCM\", \"A256GCM\", \"A128KW\", \"A192KW\", \"A256KW\", \"A256GCMKW\" given.",
        "azure-keyvault://id:secret@my-hsm.managedhsm.azure.net?tenant=t&wrap_algorithm=A256GCMKW",
    );
}

#[test]
fn testHostIsRequired() {
    let mut dsn = Dsn::new("azure-keyvault");
    dsn.user = Some(PhpString::from("id"));
    dsn.password = Some(PhpString::from("secret"));
    dsn.options.insert("tenant", Value::from("t"));
    let result = AzureKeyVaultFactory::default().create(&dsn);
    assert_throws_message(INVALID_ARGUMENT, "vault host", result);
}

#[test]
fn testClientIdIsRequired() {
    assert_refused(
        "client id",
        "azure-keyvault://my-vault.vault.azure.net?tenant=t",
    );
}

#[test]
fn testClientSecretIsRequired() {
    assert_refused(
        "client secret",
        "azure-keyvault://id@my-vault.vault.azure.net?tenant=t",
    );
}

#[test]
fn testTenantIsRequired() {
    assert_refused(
        "tenant",
        "azure-keyvault://id:secret@my-vault.vault.azure.net",
    );
}

#[test]
fn testUnknownDsnOptionIsRejected() {
    assert_refused(
        "Unknown option \"algorithms\"",
        &format!("{VAULT_DSN}&algorithms=A256GCM"),
    );
}

#[test]
fn testArrayDsnOptionIsRejected() {
    assert_refused(
        "\"tenant\" option",
        "azure-keyvault://id:secret@my-vault.vault.azure.net?tenant[]=t",
    );
}

/// `audienceOf($kms)`: the field `scope` of the token request.
fn audience(text: &str) -> String {
    let (client, requests) = azure();
    let factory = AzureKeyVaultFactory::new(Some(Arc::new(client)));
    let kms = factory.create(&dsn(text)).unwrap();
    kms.encrypt(b"app", b"hello", b"").unwrap();
    let form = vars::parse_str(requests.all()[0].body.as_bytes());
    let scope = form.get(&Key::from("scope")).unwrap();
    scope.as_string().unwrap().to_string_lossy().into_owned()
}

#[test]
fn testStandardVaultHostUsesTheVaultAudience() {
    assert_eq!("https://vault.azure.net/.default", audience(VAULT_DSN));
}

#[test]
fn testManagedHsmHostUsesTheManagedHsmAudience() {
    assert_eq!(
        "https://managedhsm.azure.net/.default",
        audience("azure-keyvault://id:secret@my-hsm.managedhsm.azure.net?tenant=t")
    );
}

#[test]
fn testLookAlikeHostDoesNotMatchManagedHsm() {
    assert_eq!(
        "https://vault.azure.net/.default",
        audience("azure-keyvault://id:secret@managedhsm-fake.example.com?tenant=t")
    );
}

#[test]
fn testAudienceOptionOverridesTheHostHeuristic() {
    assert_eq!(
        "https://vault.usgovcloudapi.net/.default",
        audience(
            "azure-keyvault://id:secret@my-hsm.managedhsm.azure.net?tenant=t&audience=https%3A%2F%2Fvault.usgovcloudapi.net%2F.default"
        )
    );
}

#[test]
fn testTheGivenHttpClientIsScopedToTheDsn() {
    let (client, requests) = azure();
    let factory = AzureKeyVaultFactory::new(Some(Arc::new(client)));
    let kms = factory.create(&dsn(VAULT_DSN)).unwrap();
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(PhpString::from("app/v1"), ciphertext.key_id);
    let urls = requests.urls();
    assert_eq!(2, urls.len());
    assert!(urls[0].starts_with("https://login.microsoftonline.com/t/oauth2/"));
    assert!(urls[1].starts_with("https://my-vault.vault.azure.net/keys/app/encrypt"));
}

/// The timeouts of both requests of an encryption.
fn timeouts(factory: &AzureKeyVaultFactory, requests: &Requests, text: &str) -> Vec<[f64; 2]> {
    let kms = factory.create(&dsn(text)).unwrap();
    kms.encrypt(b"app", b"hello", b"").unwrap();
    let requests = requests.all();
    requests.iter().map(Request::timeouts).collect()
}

#[test]
fn testTimeoutOptionsAreAppliedToTheGivenHttpClient() {
    let (client, requests) = azure();
    let factory = AzureKeyVaultFactory::new(Some(Arc::new(client)));
    let dsn = format!("{VAULT_DSN}&timeout=2.5&max_duration=7");
    assert_eq!(vec![[2.5, 7.0]; 2], timeouts(&factory, &requests, &dsn));
}

#[test]
fn testTheGivenHttpClientKeepsItsOwnTimeouts() {
    let (client, requests) = azure();
    let factory = AzureKeyVaultFactory::new(Some(with_own_timeouts(&client)));
    assert_eq!(
        vec![[42.0, 120.0]; 2],
        timeouts(&factory, &requests, VAULT_DSN)
    );
}

/// The options of the client that the factory makes.
fn default_options(text: &str) -> ([f64; 2], Option<Value>) {
    let factory = AzureKeyVaultFactory::default();
    let kms = factory.create_kms(&dsn(text)).unwrap();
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
        default_options(VAULT_DSN)
    );
}

#[test]
fn testTimeoutOptionsOverrideTheDefaultsOfTheClientBuiltByTheFactory() {
    let (timeouts, _) = default_options(&format!("{VAULT_DSN}&timeout=3&max_duration=60"));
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
        &format!("The \"{option}\" option of the \"azure-keyvault://\" DSN must be positive."),
        &format!("{VAULT_DSN}&{query}"),
    );
}
