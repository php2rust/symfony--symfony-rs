//! Port of Symfony\Component\KeyManagement\Bridge\HashiCorpVault\Tests\TransitKmsIntegrationTest.php.
//!
//! These tests use a Vault that `fixtures/vault/provision.sh` prepared:
//!
//! ```sh
//! docker run -d --name vault --cap-add=IPC_LOCK -p 8200:8200 -e VAULT_DEV_ROOT_TOKEN_ID=root \
//!     -v "$PWD/crates/hashicorp-vault-key-management/tests/fixtures/vault:/fixtures:ro" hashicorp/vault:2.1.1
//! docker exec -e VAULT_TOKEN=root vault sh /fixtures/provision.sh
//! HASHICORP_VAULT_TEST_ADDR=http://localhost:8200 HASHICORP_VAULT_TEST_TOKEN=root \
//!     cargo test -p symfony-hashicorp-vault-key-management
//! ```
//!
//! The application has only a token with a restricted policy; the
//! operator's token gives and revokes such tokens. Without the variables a
//! test says that it is skipped.
//!
//! Upstream: symfony/hashicorp-vault-key-management Tests/TransitKmsIntegrationTest.php

use std::sync::{Arc, Mutex};

use aes_gcm::aead::{Aead as _, KeyInit as _};
use aes_gcm::{Aes256Gcm, Nonce};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64, clock};
use php2rs_rustfony_hashicorp_vault_key_management::{
    KubernetesAuthTokenProvider, StaticTokenProvider, TokenProviderInterface, TransitKms,
    TransitKmsFactory,
};
use rsa::pkcs8::DecodePrivateKey as _;
use rsa::signature::{SignatureEncoding as _, Signer as _};
use symfony_http_client::HttpClient;
use symfony_http_client::shared::ConfigurableClient;
use symfony_key_management::exception::{
    DECRYPTION_FAILED, RUNTIME, Result, UNSUPPORTED_OPERATION,
};
use symfony_key_management::factory::KmsFactoryInterface as _;
use symfony_key_management::{
    Ciphertext, DataKeyGeneratorInterface as _, DecrypterInterface as _, Dsn,
    EncrypterInterface as _, base64_url_safe,
};

use crate::kubernetes_auth_token_provider_test::JwtFile;
use crate::support::{assert_throws, assert_throws_message, decoded, plaintext};

const KEY: &[u8] = b"symfony-ci";
const DERIVED_KEY: &[u8] = b"symfony-ci-derived";
const POLICY: &str = "symfony-kms";
const POLICY_WITHOUT_KEY_READ: &str = "symfony-kms-without-key-read";
const ROLE: &str = "symfony-app";
const TRANSIT_KEY: &str = include_str!("fixtures/vault/transit-key.b64");
const CIPHERTEXTS: &str = include_str!("fixtures/vault/ciphertexts.json");
const JWT_SIGNING_KEY: &str = include_str!("fixtures/vault/jwt-signing-key.pem");

/// `$array[..][..]`, with the keys of `path` between dots.
#[track_caller]
fn at(array: &PhpArray, path: &str) -> Value {
    let mut value = Value::Array(array.clone());
    for key in path.split('.') {
        let next = value.as_array().and_then(|a| a.get(&Key::from(key)));
        value = next
            .unwrap_or_else(|| panic!("no {path} in {array:?}"))
            .clone();
    }
    value
}

#[track_caller]
fn string_at(array: &PhpArray, path: &str) -> String {
    let value = at(array, path);
    value.as_string().unwrap().to_string_lossy().into_owned()
}

fn object(pairs: &[(&str, Value)]) -> PhpArray {
    PhpArray::from_iter(pairs.iter().cloned())
}

/// A test Vault.
struct Vault {
    address: String,
    client: Arc<dyn ConfigurableClient>,
    operator: Arc<dyn ConfigurableClient>,
}

/// `setUp()`: `None` skips the test.
fn vault() -> Option<Arc<Vault>> {
    let Ok(address) = std::env::var("HASHICORP_VAULT_TEST_ADDR") else {
        eprintln!(
            "skipped: set HASHICORP_VAULT_TEST_ADDR and HASHICORP_VAULT_TEST_TOKEN to run the tests against a live Vault."
        );
        return None;
    };
    let base_uri = format!("{}/v1/", address.trim_end_matches('/'));
    let token = std::env::var("HASHICORP_VAULT_TEST_TOKEN").unwrap_or_default();
    let client = HttpClient::create(object(&[("base_uri", Value::from(&*base_uri))]), 6, 50);
    let client: Arc<dyn ConfigurableClient> = Arc::new(client.unwrap());
    let headers = object(&[("X-Vault-Token", Value::from(&*token))]);
    let operator = client
        .with_options_shared(object(&[("headers", Value::Array(headers))]))
        .unwrap();
    let vault = Vault {
        address,
        client,
        operator,
    };
    let url = format!("sys/policies/acl/{POLICY}");
    let policy = vault
        .operator
        .request("GET", url.as_bytes(), PhpArray::new());
    assert_ne!(
        404,
        policy.unwrap().get_status_code().unwrap(),
        "Vault is not provisioned: run fixtures/vault/provision.sh against it first."
    );
    Some(Arc::new(vault))
}

impl Vault {
    /// `operatorRequest($method, $path, $body)`.
    fn operator_request(&self, method: &str, path: &str, body: Option<PhpArray>) -> PhpArray {
        let options = body.map_or_else(PhpArray::new, |body| {
            object(&[("json", Value::Array(body))])
        });
        let response = self.operator.request(method, path.as_bytes(), options);
        let response = response.unwrap();
        if response.get_status_code().unwrap() == 204 {
            return PhpArray::new();
        }
        response.to_array(true).unwrap()
    }

    /// `appToken($policy)`.
    fn app_token(&self, policy: &str) -> String {
        let body = object(&[
            (
                "policies",
                Value::Array(PhpArray::list([Value::from(policy)])),
            ),
            ("no_default_policy", Value::Bool(true)),
            ("ttl", Value::from("5m")),
        ]);
        let answer = self.operator_request("POST", "auth/token/create", Some(body));
        string_at(&answer, "auth.client_token")
    }

    fn revoke(&self, token: &str) {
        let body = object(&[("token", Value::from(token))]);
        self.operator_request("POST", "auth/token/revoke", Some(body));
    }

    fn look_up(&self, token: &[u8]) -> PhpArray {
        let body = object(&[("token", Value::string(token))]);
        self.operator_request("POST", "auth/token/lookup", Some(body))
    }

    /// `subjectOf($token)`.
    fn subject_of(&self, token: &[u8]) -> String {
        let entity = string_at(&self.look_up(token), "data.entity_id");
        let entity = self.operator_request("GET", &format!("identity/entity/id/{entity}"), None);
        string_at(&entity, "data.aliases.0.name")
    }

    /// `transit($tokens)`.
    fn transit(&self, tokens: Arc<dyn TokenProviderInterface>) -> TransitKms {
        TransitKms::new(Arc::clone(&self.client) as _, tokens)
    }

    fn app(&self, policy: &str) -> TransitKms {
        self.transit(Arc::new(StaticTokenProvider::new(&*self.app_token(policy))))
    }
}

/// `decryptLocally($ciphertext, $key)`: an aes256-gcm96 ciphertext is
/// `vault:v<n>:` and base64(nonce || ciphertext || tag).
fn decrypt_locally(ciphertext: &Ciphertext, key: &[u8]) -> Vec<u8> {
    let blob = ciphertext.blob.to_string_lossy().into_owned();
    let raw = base64::decode_strict(blob.splitn(3, ':').nth(2).unwrap().as_bytes()).unwrap();
    let (nonce, sealed) = raw.split_at(12);
    let nonce = Nonce::try_from(nonce).unwrap();
    let cipher = Aes256Gcm::new_from_slice(key).unwrap();
    cipher.decrypt(&nonce, sealed).unwrap()
}

/// `serviceAccountToken($subject)`.
fn service_account_token(subject: &str) -> String {
    let now = clock::time();
    let header = base64_url_safe::encode(br#"{"alg":"RS256","typ":"JWT"}"#);
    let claims = format!(
        r#"{{"sub":"{subject}","aud":"vault","iat":{now},"exp":{}}}"#,
        now + 600
    );
    let input = format!("{header}.{}", base64_url_safe::encode(claims.as_bytes()));
    let key = rsa::PrivateKey::from_pkcs8_pem(JWT_SIGNING_KEY).unwrap();
    let signature = rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(key).sign(input.as_bytes());
    format!("{input}.{}", base64_url_safe::encode(&signature.to_vec()))
}

#[test]
fn testTheProvisionedKeyIsTheCommittedOneAndCannotLeaveVault() {
    let Some(vault) = vault() else { return };
    let key = vault.operator_request("GET", "transit/keys/symfony-ci", None);
    assert_eq!(Value::Bool(true), at(&key, "data.imported_key"));
    assert_eq!(Value::Bool(false), at(&key, "data.exportable"));
    assert_eq!(Value::Bool(false), at(&key, "data.deletion_allowed"));
    assert_eq!("aes256-gcm96", string_at(&key, "data.type"));

    let ciphertext = vault.app(POLICY).encrypt(KEY, b"hello", b"").unwrap();
    let key = base64::decode(TRANSIT_KEY.as_bytes());
    assert_eq!(b"hello", &*decrypt_locally(&ciphertext, &key));
}

#[test]
fn testRoundTripThroughTheDsnWithAnApplicationToken() {
    let Some(vault) = vault() else { return };
    let (scheme, host) = vault.address.split_once("://").unwrap();
    let dsn = format!(
        "hashicorp-vault-transit://{}@{}/v1/?scheme={scheme}",
        vault.app_token(POLICY),
        host.trim_end_matches('/')
    );
    let dsn = Dsn::from_string(dsn.as_bytes()).unwrap();
    let kms = TransitKmsFactory::default().create(&dsn).unwrap();
    let ciphertext = kms.encrypt(KEY, b"hello", b"").unwrap();
    assert_eq!(b"hello", &*kms.decrypt(&ciphertext, b"").unwrap());

    let kms = kms.data_key_kms().unwrap();
    let data_key = kms.generate_data_key(KEY, 32, b"").unwrap();
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, b"").unwrap();
    assert_eq!(plaintext(&data_key), plaintext(&unwrapped));
}

/// One of the ciphertexts that were made before: the ciphertext, its AAD
/// and its plaintext.
fn fixture(name: &str) -> (Ciphertext, String, String) {
    let fixtures = decoded(CIPHERTEXTS);
    let field = |field: &str| string_at(&fixtures, &format!("{name}.{field}"));
    let ciphertext = Ciphertext::new(&*field("ciphertext"), &*field("key"));
    (ciphertext, field("aad"), field("plaintext"))
}

#[test]
fn testCiphertextsWrittenBeforeWithANonDerivedKeyStillDecrypt() {
    let Some(vault) = vault() else { return };
    let (ciphertext, aad, expected) = fixture("non-derived key");
    let plaintext = vault.app(POLICY).decrypt(&ciphertext, aad.as_bytes());
    assert_eq!(expected.as_bytes(), plaintext.unwrap());
}

#[test]
fn testCiphertextsWrittenWithAnUnframedDerivedContextAreRefused() {
    let Some(vault) = vault() else { return };
    let (ciphertext, aad, _) = fixture("derived key with AAD");
    let result = vault.app(POLICY).decrypt(&ciphertext, aad.as_bytes());
    assert_throws(DECRYPTION_FAILED, result);
}

#[test]
fn testAadIsRefusedOnANonDerivedKey() {
    let Some(vault) = vault() else { return };
    let result = vault.app(POLICY).encrypt(KEY, b"hello", b"tenant-a");
    assert_throws(UNSUPPORTED_OPERATION, result);
}

#[test]
fn testAadIsEnforcedOnADerivedKey() {
    let Some(vault) = vault() else { return };
    let kms = vault.app(POLICY);
    let ciphertext = kms.encrypt(DERIVED_KEY, b"hello", b"tenant-a").unwrap();
    assert_eq!(b"hello", &*kms.decrypt(&ciphertext, b"tenant-a").unwrap());
    assert_throws(DECRYPTION_FAILED, kms.decrypt(&ciphertext, b"tenant-b"));
}

#[test]
fn testADerivedKeyWrapsDataKeysWithoutAnAad() {
    let Some(vault) = vault() else { return };
    let kms = vault.app(POLICY_WITHOUT_KEY_READ);
    let data_key = kms.generate_data_key(DERIVED_KEY, 32, b"").unwrap();
    let unwrapped = kms.unwrap_data_key(&data_key.wrapped, b"").unwrap();
    assert_eq!(plaintext(&data_key), plaintext(&unwrapped));
}

/// Gives a new token of the application after an invalidation, and counts
/// the calls.
struct IssuedTokens {
    vault: Arc<Vault>,
    state: Mutex<(Option<PhpString>, usize)>,
}

impl TokenProviderInterface for IssuedTokens {
    fn get_token(&self) -> Result<PhpString> {
        let mut state = self.state.lock().unwrap();
        state.1 += 1;
        let issue = || PhpString::from(&*self.vault.app_token(POLICY));
        Ok(state.0.get_or_insert_with(issue).clone())
    }

    fn invalidate_token(&self, token: &[u8]) {
        let mut state = self.state.lock().unwrap();
        if state.0.as_ref().is_some_and(|t| t.as_bytes() == token) {
            state.0 = None;
        }
    }
}

#[test]
fn testRevokedTokenIsReplacedAndTheRequestRetried() {
    let Some(vault) = vault() else { return };
    let tokens = Arc::new(IssuedTokens {
        vault: Arc::clone(&vault),
        state: Mutex::default(),
    });
    let kms = vault.transit(Arc::clone(&tokens) as _);
    let ciphertext = kms.encrypt(KEY, b"hello", b"").unwrap();
    let token = tokens.state.lock().unwrap().0.clone().unwrap();
    vault.revoke(&token.to_string_lossy());
    assert_eq!(b"hello", &*kms.decrypt(&ciphertext, b"").unwrap());
    assert_eq!(3, tokens.state.lock().unwrap().1);
}

/// A token that never changes, with the number of its invalidations.
struct CountedToken(String, Mutex<usize>);

impl TokenProviderInterface for CountedToken {
    fn get_token(&self) -> Result<PhpString> {
        Ok(PhpString::from(&*self.0))
    }

    fn invalidate_token(&self, _token: &[u8]) {
        *self.1.lock().unwrap() += 1;
    }
}

#[test]
fn testMissingKeyReadCapabilityIsReportedWithoutRetry() {
    let Some(vault) = vault() else { return };
    let token = vault.app_token(POLICY_WITHOUT_KEY_READ);
    let tokens = Arc::new(CountedToken(token, Mutex::default()));
    let kms = vault.transit(Arc::clone(&tokens) as _);
    let result = kms.encrypt(DERIVED_KEY, b"hello", b"tenant-a");
    let e = assert_throws_message(RUNTIME, "HTTP 403", result);
    let message = e.message.to_string_lossy();
    assert!(message.contains("permission denied"));
    assert!(!message.contains("invalid token"));
    assert_eq!(0, *tokens.1.lock().unwrap());
}

#[test]
fn testKubernetesAuthTokenProviderLogsInAgainWithTheRotatedServiceAccountToken() {
    let Some(vault) = vault() else { return };
    let jwt = JwtFile::new(&service_account_token("system:serviceaccount:app:first"));
    let client = Arc::clone(&vault.client);
    let tokens = KubernetesAuthTokenProvider::new(client, ROLE).with_jwt_path(jwt.path());
    let tokens = Arc::new(tokens);
    let kms = vault.transit(Arc::clone(&tokens) as _);
    let ciphertext = kms.encrypt(KEY, b"hello", b"").unwrap();
    let first = tokens.get_token().unwrap();

    jwt.write(&service_account_token("system:serviceaccount:app:rotated"));
    vault.revoke(&first.to_string_lossy());
    assert_eq!(b"hello", &*kms.decrypt(&ciphertext, b"").unwrap());

    let second = tokens.get_token().unwrap();
    assert_ne!(first, second);
    let policies = at(&vault.look_up(second.as_bytes()), "data.policies");
    let policies: Vec<_> = policies
        .as_array()
        .unwrap()
        .values()
        .filter(|policy| **policy != Value::from("default"))
        .cloned()
        .collect();
    assert_eq!(vec![Value::from(POLICY)], policies);
    let subject = vault.subject_of(second.as_bytes());
    assert_eq!("system:serviceaccount:app:rotated", subject);
}
