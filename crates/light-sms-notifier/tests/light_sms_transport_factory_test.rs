//! Upstream: symfony/light-sms-notifier Tests/LightSmsTransportFactoryTest.php

use php2rs_rustfony_light_sms_notifier::LightSmsTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> LightSmsTransportFactory {
    LightSmsTransportFactory::default()
}

#[rstest]
#[case::d0(
    "lightsms://host.test?from=0611223344",
    "lightsms://login:token@host.test?from=0611223344"
)]
fn testCreate(factory: LightSmsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "lightsms://login:token@default?from=37061234567")]
#[case::d1(false, "somethingElse://login:token@default?from=37061234567")]
fn testSupports(factory: LightSmsTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://login:token@default?from=37061234567", None)]
#[case::d1("somethingElse://login:token@default", None)]
fn testUnsupportedSchemeException(
    factory: LightSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("lightsms://login@default?from=37061234567", None)]
#[case::d1("lightsms://:token@default?from=37061234567", None)]
fn testIncompleteDsnException(
    factory: LightSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
