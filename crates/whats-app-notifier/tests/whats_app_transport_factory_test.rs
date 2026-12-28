//! Upstream: symfony/whats-app-notifier Tests/WhatsAppTransportFactoryTest.php

use php2rs_rustfony_whats_app_notifier::WhatsAppTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> WhatsAppTransportFactory {
    WhatsAppTransportFactory::default()
}

#[rstest]
#[case::d0(
    "whatsapp://graph.facebook.com?phone_number_id=123456789&api_version=v26.0",
    "whatsapp://token@default?phone_number_id=123456789"
)]
fn testCreate(factory: WhatsAppTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "whatsapp://token@host.test?phone_number_id=123456789")]
#[case::d1(false, "somethingElse://token@default?phone_number_id=123456789")]
fn testSupports(factory: WhatsAppTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://login:apiKey@default")]
fn testUnsupportedSchemeException(factory: WhatsAppTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_token("whatsapp://host.test?phone_number_id=123456789")]
fn testIncompleteDsnException(factory: WhatsAppTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_option("whatsapp://token@host.test")]
fn testMissingRequiredOptionException(factory: WhatsAppTransportFactory, #[case] dsn: &str) {
    test_case::missing_required_option_exception(&factory, dsn, None);
}
