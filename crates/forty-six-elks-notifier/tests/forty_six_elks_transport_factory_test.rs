//! Upstream: symfony/forty-six-elks-notifier Tests/FortySixElksTransportFactoryTest.php

use php2rs_rustfony_forty_six_elks_notifier::FortySixElksTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> FortySixElksTransportFactory {
    FortySixElksTransportFactory::default()
}

#[rstest]
#[case::d0(
    "forty-six-elks://host.test?from=Symfony",
    "forty-six-elks://api_username:api_password@host.test?from=Symfony"
)]
fn testCreate(factory: FortySixElksTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "forty-six-elks://api_key@default")]
#[case::d1(false, "somethingElse://api_key@default")]
fn testSupports(factory: FortySixElksTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://api_key@default", None)]
fn testUnsupportedSchemeException(
    factory: FortySixElksTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("forty-six-elks://default", None)]
fn testIncompleteDsnException(
    factory: FortySixElksTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
