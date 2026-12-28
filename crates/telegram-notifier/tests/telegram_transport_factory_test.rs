//! Upstream: symfony/telegram-notifier Tests/TelegramTransportFactoryTest.php

use php2rs_rustfony_telegram_notifier::TelegramTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> TelegramTransportFactory {
    TelegramTransportFactory::default()
}

#[rstest]
#[case::d0(
    "telegram://host.test?channel=testChannel",
    "telegram://user:password@host.test?channel=testChannel"
)]
#[case::d1(
    "telegram://host.test?channel=testChannel&ssl=false",
    "telegram://user:password@host.test?channel=testChannel&sslmode=disable"
)]
#[case::d2(
    "telegram://host.test?channel=testChannel&ssl=false",
    "telegram://user:password@host.test?channel=testChannel&ssl=false"
)]
#[case::d3(
    "telegram://host.test?channel=testChannel",
    "telegram://user:password@host.test?channel=testChannel&ssl=true"
)]
fn testCreate(factory: TelegramTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "telegram://host?channel=testChannel")]
#[case::d1(false, "somethingElse://host?channel=testChannel")]
fn testSupports(factory: TelegramTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://user:pwd@host", None)]
fn testUnsupportedSchemeException(
    factory: TelegramTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_password("telegram://token@host.test?channel=testChannel", None)]
#[case::missing_token("telegram://host.test?channel=testChannel", None)]
fn testIncompleteDsnException(
    factory: TelegramTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
