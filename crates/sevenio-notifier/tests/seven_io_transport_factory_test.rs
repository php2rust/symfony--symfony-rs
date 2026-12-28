//! Upstream: symfony/sevenio-notifier Tests/SevenIoTransportFactoryTest.php

use php2rs_rustfony_sevenio_notifier::SevenIoTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SevenIoTransportFactory {
    SevenIoTransportFactory::default()
}

#[rstest]
#[case::d0("sevenio://host.test", "sevenio://apiKey@host.test")]
#[case::d1(
    "sevenio://host.test?from=TEST",
    "sevenio://apiKey@host.test?from=TEST"
)]
fn testCreate(factory: SevenIoTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "sevenio://apiKey@default?from=TEST")]
#[case::d1(false, "somethingElse://apiKey@default?from=TEST")]
fn testSupports(factory: SevenIoTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default?from=FROM", None)]
fn testUnsupportedSchemeException(
    factory: SevenIoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_api_key("sevenio://host?from=TEST", None)]
fn testIncompleteDsnException(
    factory: SevenIoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
