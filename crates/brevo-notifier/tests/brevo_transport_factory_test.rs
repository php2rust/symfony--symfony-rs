//! Upstream: symfony/brevo-notifier Tests/BrevoTransportFactoryTest.php

use php2rs_rustfony_brevo_notifier::BrevoTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> BrevoTransportFactory {
    BrevoTransportFactory::default()
}

#[rstest]
#[case::d0(
    "brevo://host.test?sender=0611223344",
    "brevo://apiKey@host.test?sender=0611223344"
)]
fn testCreate(factory: BrevoTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "brevo://apiKey@default?sender=0611223344")]
#[case::d1(false, "somethingElse://apiKey@default?sender=0611223344")]
fn testSupports(factory: BrevoTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::missing_api_key("brevo://default?sender=0611223344")]
fn testIncompleteDsnException(factory: BrevoTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}

#[rstest]
#[case::missing_option_sender("brevo://apiKey@host.test")]
fn testMissingRequiredOptionException(factory: BrevoTransportFactory, #[case] dsn: &str) {
    test_case::missing_required_option_exception(&factory, dsn, None);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default?sender=0611223344")]
#[case::d1("somethingElse://apiKey@host")]
fn testUnsupportedSchemeException(factory: BrevoTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}
