//! Upstream: symfony/click-send-notifier Tests/ClickSendTransportFactoryTest.php

use php2rs_rustfony_click_send_notifier::ClickSendTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> ClickSendTransportFactory {
    ClickSendTransportFactory::default()
}

#[rstest]
#[case::d0("clicksend://host.test", "clicksend://apiUsername:ApiKey@host.test")]
#[case::d1(
    "clicksend://host.test?from=15556667777",
    "clicksend://apiUsername:ApiKey@host.test?from=15556667777"
)]
#[case::d2(
    "clicksend://host.test?source=api",
    "clicksend://apiUsername:ApiKey@host.test?source=api"
)]
#[case::d3(
    "clicksend://host.test?list_id=1",
    "clicksend://apiUsername:ApiKey@host.test?list_id=1"
)]
#[case::d4(
    "clicksend://host.test?from_email=foo%40bar.com",
    "clicksend://apiUsername:ApiKey@host.test?from_email=foo%40bar.com"
)]
#[case::d5(
    "clicksend://host.test?from=15556667777&source=api&list_id=1&from_email=foo%40bar.com",
    "clicksend://apiUsername:ApiKey@host.test?from=15556667777&source=api&list_id=1&from_email=foo%40bar.com"
)]
fn testCreate(factory: ClickSendTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::missing_api_username_and_api_key("clicksend://@default")]
#[case::missing_api_username_or_api_key("clicksend://apiUsername@default")]
fn testIncompleteDsnException(factory: ClickSendTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}

#[rstest]
#[case::d0(true, "clicksend://apiUsername:apiKey@default")]
#[case::d1(false, "somethingElse://apiUsername:apiKey@default")]
fn testSupports(factory: ClickSendTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiUsername:apiKey@default")]
fn testUnsupportedSchemeException(factory: ClickSendTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}
