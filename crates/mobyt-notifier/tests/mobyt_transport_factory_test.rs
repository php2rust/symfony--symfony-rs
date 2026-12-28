//! Upstream: symfony/mobyt-notifier Tests/MobytTransportFactoryTest.php

use php2rs_rustfony_mobyt_notifier::MobytTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> MobytTransportFactory {
    MobytTransportFactory::default()
}

#[rstest]
#[case::d0(
    "mobyt://host.test?from=FROM&type_quality=LL",
    "mobyt://accountSid:authToken@host.test?from=FROM"
)]
#[case::d1(
    "mobyt://host.test?from=FROM&type_quality=N",
    "mobyt://accountSid:authToken@host.test?from=FROM&type_quality=N"
)]
fn testCreate(factory: MobytTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "mobyt://accountSid:authToken@host.test?from=FROM")]
#[case::d1(false, "somethingElse://accountSid:authToken@host.test?from=FROM")]
fn testSupports(factory: MobytTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://accountSid:authToken@host.test?from=FROM", None)]
#[case::d1("somethingElse://accountSid:authToken@host.test", None)]
fn testUnsupportedSchemeException(
    factory: MobytTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("mobyt://host.test?from=FROM", None)]
#[case::missing_option_from("mobyt://accountSid:authToken@host", None)]
fn testIncompleteDsnException(
    factory: MobytTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
