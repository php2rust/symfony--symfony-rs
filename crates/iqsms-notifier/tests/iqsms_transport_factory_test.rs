//! Upstream: symfony/iqsms-notifier Tests/IqsmsTransportFactoryTest.php

use php2rs_rustfony_iqsms_notifier::IqsmsTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> IqsmsTransportFactory {
    IqsmsTransportFactory::default()
}

#[rstest]
#[case::d0(
    "iqsms://host.test?from=FROM",
    "iqsms://login:password@host.test?from=FROM"
)]
fn testCreate(factory: IqsmsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "iqsms://login:password@default?from=FROM")]
#[case::d1(false, "somethingElse://login:password@default?from=FROM")]
fn testSupports(factory: IqsmsTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://login:password@default?from=FROM", None)]
#[case::d1("somethingElse://login:password@default", None)]
fn testUnsupportedSchemeException(
    factory: IqsmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_login("iqsms://:password@host.test?from=FROM", None)]
#[case::missing_password("iqsms://login:@host.test?from=FROM", None)]
#[case::missing_credentials("iqsms://@host.test?from=FROM", None)]
fn testIncompleteDsnException(
    factory: IqsmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("iqsms://login:password@default", None)]
fn testMissingRequiredOptionException(
    factory: IqsmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
