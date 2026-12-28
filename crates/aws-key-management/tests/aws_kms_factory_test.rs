//! Port of Symfony\Component\KeyManagement\Bridge\AwsKms\Tests\AwsKmsFactoryTest.php.
//!
//! Upstream: symfony/aws-key-management Tests/AwsKmsFactoryTest.php

use std::sync::Arc;

use php2rs_async_aws_core::Configuration;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_aws_key_management::{AwsKms, AwsKmsFactory};
use rstest::rstest;
use symfony_http_client::HttpClientInterface as _;
use symfony_http_client::retry::GenericRetryStrategy;
use symfony_http_client::retryable_http_client::RetryableHttpClient;
use symfony_http_client::shared::ConfigurableClient;
use symfony_key_management::exception::{INVALID_ARGUMENT, UNSUPPORTED_SCHEME};
use symfony_key_management::factory::KmsFactoryInterface as _;
use symfony_key_management::{Dsn, EncrypterInterface as _};

use crate::support::{
    Request, assert_throws, assert_throws_message, float, mock_with, ok, response,
};

/// `['CiphertextBlob' => base64_encode('blob'), 'KeyId' => ...]`.
const ANSWER: &str = r#"{"CiphertextBlob":"YmxvYg==","KeyId":"arn:aws:kms:eu-west-1:111:key/abc"}"#;

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

/// `(new AwsKmsFactory())->create(Dsn::fromString($dsn))`.
fn create(text: &str) -> AwsKms {
    AwsKmsFactory::new(None).create_kms(&dsn(text)).unwrap()
}

/// `self::getKmsClient($kms)->getConfiguration()`.
fn configuration(kms: &AwsKms) -> &Configuration {
    kms.client().get_configuration()
}

/// The option of a configuration.
#[track_caller]
fn assert_option(expected: &str, kms: &AwsKms, name: &str) {
    assert_eq!(Some(expected), configuration(kms).get(name).unwrap());
}

/// `timeout`, `max_duration` and `max_redirects` of the options.
fn limits(options: &PhpArray) -> (f64, f64, Option<Value>) {
    let get = |name: &str| options.get(&Key::from(name));
    (
        float(get("timeout")),
        float(get("max_duration")),
        get("max_redirects").cloned(),
    )
}

/// Encrypts with a KMS over `client`.
fn encrypt_with(client: impl ConfigurableClient + 'static, text: &str) -> Vec<u8> {
    let factory = AwsKmsFactory::new(Some(Arc::new(client)));
    let kms = factory.create_kms(&dsn(text)).unwrap();
    let ciphertext = kms.encrypt(b"alias/app", b"hello", b"").unwrap();
    ciphertext.blob.as_bytes().to_vec()
}

#[test]
fn testSupportsTheAwsKmsScheme() {
    let factory = AwsKmsFactory::new(None);
    assert!(factory.supports(&dsn("aws-kms://default?region=eu-west-1")));
    assert!(!factory.supports(&dsn("hashicorp-vault-transit://t@vault.local/v1/")));
}

#[test]
fn testCreateBuildsAnAwsKmsAndConfiguresTheDefaultEndpoint() {
    let dsn = dsn("aws-kms://default?region=eu-west-1");
    let kms = AwsKmsFactory::new(None).create(&dsn).unwrap();
    assert_eq!(AwsKms::CLASS, kms.class());

    let kms = AwsKmsFactory::new(None).create_kms(&dsn).unwrap();
    assert_option("eu-west-1", &kms, "region");
    assert!(configuration(&kms).is_default("endpoint").unwrap());
}

#[test]
fn testCreateForwardsExplicitCredentials() {
    let kms = create("aws-kms://AKIA:SECRET@default?region=eu-west-1&session_token=ST");
    assert_option("AKIA", &kms, "accessKeyId");
    assert_option("SECRET", &kms, "accessKeySecret");
    assert_option("ST", &kms, "sessionToken");
}

#[test]
fn testCustomEndpointIsBuiltFromHostAndPort() {
    let kms = create("aws-kms://localhost:4566?region=eu-west-1");
    assert_option("https://localhost:4566", &kms, "endpoint");
}

#[test]
fn testSchemeOptionAllowsHttpEndpointForLocalSandboxes() {
    let kms = create("aws-kms://localhost:4566?region=eu-west-1&scheme=http");
    assert_option("http://localhost:4566", &kms, "endpoint");
}

#[track_caller]
fn assert_refused(message: &str, text: &str) {
    let result = AwsKmsFactory::new(None).create(&dsn(text));
    assert_throws_message(INVALID_ARGUMENT, message, result);
}

#[test]
fn testSchemeOptionRejectsArbitraryValues() {
    assert_refused(
        "\"scheme\" option",
        "aws-kms://localhost:4566?region=eu-west-1&scheme=ftp",
    );
}

#[test]
fn testSchemeOptionIsRejectedWithDefaultHost() {
    assert_refused(
        "\"default\" host always uses the public AWS endpoint over HTTPS",
        "aws-kms://default?region=eu-west-1&scheme=http",
    );
}

#[test]
fn testCreateRejectsADsnWithoutRegion() {
    assert_refused("region", "aws-kms://default");
}

#[test]
fn testAccessKeyWithoutSecretKeyIsRejected() {
    assert_refused("secret key", "aws-kms://AKIA@default?region=eu-west-1");
}

#[test]
fn testSecretKeyWithoutAccessKeyIsRejected() {
    assert_refused(
        "access key id",
        "aws-kms://:SECRET@default?region=eu-west-1",
    );
}

#[test]
fn testUnknownDsnOptionIsRejected() {
    assert_refused(
        "Unknown option \"sesion_token\"",
        "aws-kms://default?region=eu-west-1&sesion_token=ST",
    );
}

#[test]
fn testArrayDsnOptionIsRejected() {
    assert_refused(
        "\"session_token\" option",
        "aws-kms://default?region=eu-west-1&session_token[]=ST",
    );
}

#[test]
fn testCreateRejectsADsnWithAnUnknownScheme() {
    let dsn = dsn("hashicorp-vault-transit://t@vault.local/v1/");
    assert_throws(UNSUPPORTED_SCHEME, AwsKmsFactory::new(None).create(&dsn));
}

#[test]
fn testTheGivenHttpClientIsHandedToTheAwsClient() {
    let (client, requests) = mock_with(None, |_, _| ok(ANSWER));
    encrypt_with(client, "aws-kms://AKIA:SECRET@default?region=eu-west-1");

    assert_eq!(
        vec!["https://kms.eu-west-1.amazonaws.com/"],
        requests.urls()
    );
}

/// The limits of the requests that an encryption makes.
fn request_limits(requests: &[Request]) -> Vec<(f64, f64, Option<Value>)> {
    requests.iter().map(|r| limits(&r.options)).collect()
}

#[test]
fn testTheGivenHttpClientKeepsItsOwnTimeoutsButDoesNotFollowRedirects() {
    let (client, requests) = mock_with(None, |_, _| ok(ANSWER));
    let mut options = PhpArray::new();
    options.insert("timeout", Value::Float(42.0));
    options.insert("max_duration", Value::Float(120.0));
    options.insert("max_redirects", Value::Int(5));
    let client = client.with_options(options).unwrap();
    encrypt_with(
        client,
        "aws-kms://AKIA:SECRET@default?region=eu-west-1&session_token=ST",
    );

    assert_eq!(
        vec![(42.0, 120.0, Some(Value::Int(0)))],
        request_limits(&requests.all())
    );
}

#[test]
fn testTimeoutOptionsAreAppliedToTheGivenHttpClient() {
    let (client, requests) = mock_with(None, |_, _| ok(ANSWER));
    encrypt_with(
        client,
        "aws-kms://AKIA:SECRET@default?region=eu-west-1&timeout=2.5&max_duration=7",
    );

    assert_eq!(
        vec![(2.5, 7.0, Some(Value::Int(0)))],
        request_limits(&requests.all())
    );
}

#[test]
fn testTheGivenHttpClientKeepsRetryingWhenTimeoutOptionsAreApplied() {
    let (client, requests) = mock_with(None, |_, count| {
        if count == 1 {
            response(503, "")
        } else {
            ok(ANSWER)
        }
    });
    let codes = PhpArray::list([Value::Int(503)]);
    let strategy = GenericRetryStrategy::new(codes, 0, 2.0, 0, 0.1).unwrap();
    let client = RetryableHttpClient::new(client, Some(Arc::new(strategy)), 3, None);
    let blob = encrypt_with(
        client,
        "aws-kms://AKIA:SECRET@default?region=eu-west-1&timeout=2.5&max_duration=7",
    );

    assert_eq!(b"blob".to_vec(), blob);
    let timeouts: Vec<f64> = requests.all().iter().map(|r| r.timeouts()[0]).collect();
    assert_eq!(vec![2.5, 2.5], timeouts);
}

/// The class and the options of the client that the factory builds. The
/// client keeps no name of its strategy: `create_retryable_client()` always
/// gives the one of AWS.
#[track_caller]
fn assert_built_client(timeout: f64, max_duration: f64, text: &str) {
    let kms = create(text);
    let client = kms.client().api().http_client();
    assert_eq!(
        "Symfony\\Component\\HttpClient\\RetryableHttpClient",
        client.class_name()
    );
    let options = client.default_options().unwrap();
    assert_eq!(
        (timeout, max_duration, Some(Value::Int(0))),
        limits(options)
    );
}

#[test]
fn testTheClientBuiltByTheFactoryHasDefaultTimeoutsAndTheAwsRetryStrategy() {
    assert_built_client(5.0, 10.0, "aws-kms://default?region=eu-west-1");
}

#[test]
fn testTimeoutOptionsOverrideTheDefaultsOfTheClientBuiltByTheFactory() {
    assert_built_client(
        3.0,
        60.0,
        "aws-kms://default?region=eu-west-1&timeout=3&max_duration=60",
    );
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
        &format!("The \"{option}\" option of the \"aws-kms://\" DSN must be positive."),
        &format!("aws-kms://default?region=eu-west-1&{query}"),
    );
}
