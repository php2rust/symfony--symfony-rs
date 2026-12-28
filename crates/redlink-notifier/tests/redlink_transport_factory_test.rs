//! Upstream: symfony/redlink-notifier Tests/RedlinkTransportFactoryTest.php

use php2rs_rustfony_redlink_notifier::RedlinkTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> RedlinkTransportFactory {
    RedlinkTransportFactory::default()
}

#[rstest]
#[case::d0(
    "redlink://api.redlink.pl?from=TEST&version=v2.1",
    "redlink://aaaaa:bbbbbb@api.redlink.pl?from=TEST&version=v2.1"
)]
fn testCreate(factory: RedlinkTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "redlink://aaaaa:bbbbbb@default?from=TEST")]
#[case::d1(false, "somethingElse://aaaaa:bbbbbb@default?from=TEST")]
fn testSupports(factory: RedlinkTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "somethingElse://apiToken:appToken@default?from=FROM&version=FROM",
    None
)]
#[case::d1("somethingElse://apiToken:appToken@default?from=FROM", None)]
#[case::d2("somethingElse://apiToken:appToken@default", None)]
fn testUnsupportedSchemeException(
    factory: RedlinkTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("redlink://aaaaa@default?from=TEST", None)]
#[case::d1("redlink://:bbbbbb@default?from=TEST", None)]
fn testIncompleteDsnException(
    factory: RedlinkTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("redlink://apiToken:appToken@default", None)]
#[case::missing_option_version("redlink://apiToken:appToken@default?from=TEST", None)]
fn testMissingRequiredOptionException(
    factory: RedlinkTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
