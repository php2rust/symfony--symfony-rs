//! Upstream: symfony/go-ip-notifier Tests/GoIpTransportFactoryTest.php

use php2rs_rustfony_go_ip_notifier::GoIpTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> GoIpTransportFactory {
    GoIpTransportFactory::default()
}

#[rstest]
#[case::d0(
    "goip://host.test:9000?sim_slot=31",
    "goip://user:pass@host.test:9000?sim_slot=31"
)]
fn testCreate(factory: GoIpTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "goip://root:root@host.test:9000?sim_slot=31")]
#[case::d1(false, "somethingElse://root:root@host.test:9000?sim_slot=31")]
fn testSupports(factory: GoIpTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://user:pass@host.test?sim_slot=2", None)]
fn testUnsupportedSchemeException(
    factory: GoIpTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_username_or_password("goip://host.test?sim_slot=4", None)]
fn testIncompleteDsnException(
    factory: GoIpTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_required_option_sim_slot("goip://user:pass@host.test", None)]
fn testMissingRequiredOptionException(
    factory: GoIpTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
