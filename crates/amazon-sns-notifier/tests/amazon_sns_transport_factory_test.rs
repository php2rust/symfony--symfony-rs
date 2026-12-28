//! Port of Symfony\Component\Notifier\Bridge\AmazonSns\Tests\AmazonSnsTransportFactoryTest.php.
//!
//! Upstream: symfony/amazon-sns-notifier Tests/AmazonSnsTransportFactoryTest.php

use php2rs_rustfony_amazon_sns_notifier::AmazonSnsTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;
use symfony_notifier::transport::Dsn;

/// `new AmazonSnsTransportFactory()`. Upstream sets `AWS_PROFILE` and
/// `AWS_REGION` in `$_ENV`; the Rust `Configuration` reads no `$_ENV`,
/// and its default region is the same `us-east-1`.
#[fixture]
fn factory() -> AmazonSnsTransportFactory {
    AmazonSnsTransportFactory::default()
}

#[rstest]
#[case::d0("sns://host.test?region=us-east-1", "sns://host.test")]
#[case::d1(
    "sns://host.test?region=us-east-1",
    "sns://accessId:accessKey@host.test"
)]
#[case::d2("sns://host.test?region=eu-west-3", "sns://host.test?region=eu-west-3")]
fn testCreate(factory: AmazonSnsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "sns://default")]
#[case::d1(false, "somethingElse://default")]
fn testSupports(factory: AmazonSnsTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://default", None)]
fn testUnsupportedSchemeException(
    factory: AmazonSnsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::https_by_default("sns://host.test", "https://host.test")]
#[case::ssl_disabled("sns://host.test?ssl=false", "http://host.test")]
#[case::ssl_enabled("sns://host.test?ssl=true", "https://host.test")]
#[case::legacy_sslmode("sns://host.test?sslmode=disable", "http://host.test")]
#[case::ssl_wins_over_sslmode("sns://host.test?ssl=true&sslmode=disable", "https://host.test")]
fn testEndpointUsesTheConfiguredScheme(
    factory: AmazonSnsTransportFactory,
    #[case] dsn: &str,
    #[case] expected_endpoint: &str,
) {
    let transport = factory.create_amazon_sns(&Dsn::new(dsn).unwrap()).unwrap();

    assert_eq!(
        Some(expected_endpoint),
        transport
            .sns_client()
            .get_configuration()
            .get("endpoint")
            .unwrap()
    );
}
