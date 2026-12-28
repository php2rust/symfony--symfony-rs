//! Upstream: symfony/simple-textin-notifier Tests/SimpleTextinTransportFactoryTest.php

use php2rs_rustfony_simple_textin_notifier::SimpleTextinTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SimpleTextinTransportFactory {
    SimpleTextinTransportFactory::default()
}

#[rstest]
#[case::d0("simpletextin://host.test", "simpletextin://ApiKey@host.test")]
#[case::d1(
    "simpletextin://host.test?from=15556667777",
    "simpletextin://ApiKey@host.test?from=15556667777"
)]
fn testCreate(factory: SimpleTextinTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "simpletextin://apiKey@default")]
#[case::d1(false, "somethingElse://apiKey@default")]
fn testSupports(factory: SimpleTextinTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default", None)]
fn testUnsupportedSchemeException(
    factory: SimpleTextinTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_api_key("simpletextin://@default", None)]
fn testIncompleteDsnException(
    factory: SimpleTextinTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
