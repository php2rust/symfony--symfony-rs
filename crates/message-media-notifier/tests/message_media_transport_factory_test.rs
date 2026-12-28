//! Upstream: symfony/message-media-notifier Tests/MessageMediaTransportFactoryTest.php

use php2rs_rustfony_message_media_notifier::MessageMediaTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> MessageMediaTransportFactory {
    MessageMediaTransportFactory::default()
}

#[rstest]
#[case::d0(
    "messagemedia://host.test",
    "messagemedia://apiKey:apiSecret@host.test"
)]
#[case::d1(
    "messagemedia://host.test?from=TEST",
    "messagemedia://apiKey:apiSecret@host.test?from=TEST"
)]
fn testCreate(factory: MessageMediaTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "messagemedia://apiKey:apiSecret@default")]
#[case::d1(false, "somethingElse://apiKey:apiSecret@default")]
fn testSupports(factory: MessageMediaTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey:apiSecret@default", None)]
fn testUnsupportedSchemeException(
    factory: MessageMediaTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("messagemedia://apiKey@default", None)]
#[case::d1("messagemedia://:apiSecret@default", None)]
fn testIncompleteDsnException(
    factory: MessageMediaTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
