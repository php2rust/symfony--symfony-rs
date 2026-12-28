//! Upstream: symfony/line-notify-notifier Tests/LineNotifyTransportFactoryTest.php

use php2rs_rustfony_line_notify_notifier::LineNotifyTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;
use symfony_notifier::transport::Dsn;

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
fn testCreateIsDeprecated(factory: LineNotifyTransportFactory) {
    let (transport, deprecations) = symfony_deprecation_contracts::collect(|| {
        factory.create_line_notify(&Dsn::new("linenotify://token@default").unwrap())
    });

    transport.unwrap();
    assert_eq!(
        vec![
            "Since symfony/line-notify-notifier 8.2: The \"symfony/line-notify-notifier\" package is deprecated as LINE Notify was shut down, use \"symfony/line-bot-notifier\" instead."
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message))
            .collect::<Vec<_>>()
    );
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
