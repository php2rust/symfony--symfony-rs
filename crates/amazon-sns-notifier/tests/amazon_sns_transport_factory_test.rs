//! Port of Symfony\Component\Notifier\Bridge\AmazonSns\Tests\AmazonSnsTransportFactoryTest.php.
//!
//! Upstream: symfony/amazon-sns-notifier Tests/AmazonSnsTransportFactoryTest.php

use rstest::{fixture, rstest};
use symfony_amazon_sns_notifier::AmazonSnsTransportFactory;
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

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
