//! Upstream: symfony/line-notify-notifier Tests/LineNotifyTransportFactoryTest.php

use rstest::{fixture, rstest};
use symfony_line_notify_notifier::LineNotifyTransportFactory;
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> LineNotifyTransportFactory {
    LineNotifyTransportFactory::default()
}

#[rstest]
#[case::d0("linenotify://host.test", "linenotify://token@host.test")]
fn testCreate(factory: LineNotifyTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "linenotify://host")]
#[case::d1(false, "somethingElse://host")]
fn testSupports(factory: LineNotifyTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host", None)]
fn testUnsupportedSchemeException(
    factory: LineNotifyTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("linenotify://host.test", None)]
fn testIncompleteDsnException(
    factory: LineNotifyTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
